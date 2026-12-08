// SPDX-License-Identifier: GPL-3.0-only
use super::{Approval, Kit, Plan, Registry, discovery::Discovery, migration};
use crate::config::{Config, Source, java_provider_id};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

/// The 0.3.0 release only takes new Java Provider plans at startup.
pub(crate) struct Release {
    sources: Vec<(usize, Source)>,
    discovery: Discovery,
}

fn java_sources(config: &Config) -> impl Iterator<Item = (usize, &str, &Source)> {
    config.loadlist.iter().enumerate().filter_map(|(index, source)| {
        Some((index, java_provider_id(&source.api)?, source))
    })
}

fn approved_kit(root: &Path) -> Option<Kit> {
    let bytes = crate::profile::resolver::local(root, "JavaWorker/approved.json", 4096).ok()?;
    serde_json::from_slice::<Kit>(&bytes).ok().filter(|kit| kit.schema == 1)
}

fn has_provider_approval(root: &Path, id: &str) -> bool {
    crate::profile::resolver::local(root, &format!("JavaProviders/{id}.json"), 4096)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Approval>(&bytes).ok())
        .is_some_and(|approval| matches!(approval.schema, 1 | 2))
}

impl Release {
    #[cfg(test)]
    pub(crate) fn start(root: &Path, config: &Config) -> (Self, Registry) {
        Self::prepare(root, &mut config.clone(), false, &Arc::new(AtomicBool::new(false)))
    }

    pub(crate) fn prepare(
        root: &Path,
        config: &mut Config,
        fresh: bool,
        cancelled: &Arc<AtomicBool>,
    ) -> (Self, Registry) {
        let mut registry = Registry::load_at_start(root, config);
        let discovery = root.canonicalize().ok().and_then(|path| {
            let kit = approved_kit(&path)?;
            Some(Discovery::start(&path, config, fresh, &mut registry, &kit, cancelled))
        }).unwrap_or_default();
        let sources = java_sources(config)
            .map(|(index, _, source)| (index, source.clone()))
            .collect();
        (Self { sources, discovery }, registry)
    }

    pub(crate) fn observe(&mut self, root: &Path, config: &Config, previous: &Registry) -> Registry {
        let mut requested = BTreeMap::new();
        for (index, id, source) in java_sources(config).filter(|(_, _, source)| source.enabled()) {
            requested.entry(id).or_insert((index, source));
        }
        let started: BTreeMap<_, _> = self.sources.iter()
            .filter(|(_, source)| source.enabled())
            .rev()
            .filter_map(|(index, source)| Some((java_provider_id(&source.api)?, (*index, source))))
            .collect();
        let mut pending = BTreeSet::new();
        let mut active = BTreeMap::new();
        let canonical = (!requested.is_empty() || !self.discovery.is_empty())
            .then(|| root.canonicalize().ok()).flatten();
        let kit = canonical.as_deref().and_then(approved_kit);
        for (id, (index, source)) in requested {
            let source_changed = started.get(id).is_none_or(|(old_index, old_source)| {
                *old_index != index || old_source.fingerprint() != source.fingerprint()
            });
            let approval = canonical.as_deref().zip(kit.as_ref())
                .filter(|(root, _)| has_provider_approval(root, id));
            let Some((root, kit)) = approval else {
                if source_changed {
                    pending.insert(id.to_owned());
                }
                continue;
            };
            let Ok(restricted) = Plan::restricted(source) else {
                pending.insert(id.to_owned());
                continue;
            };
            let old = previous.0.get(id).filter(|provider| !provider.plan.discovered && provider.lease.active());
            if let Some(old) = old.filter(|old| old.plan.root == root && (!restricted || old.plan.restricted)) {
                active.insert(id.to_owned(), old.clone());
            }
            let requested_plan = Plan::load(root, id, source, kit);
            if source_changed || match (&requested_plan, old) {
                (Ok(plan), Some(old)) => old.plan.as_ref() != plan,
                (Err(_), Some(_)) | (Ok(_), None) => true,
                (Err(_), None) => false,
            } {
                pending.insert(id.to_owned());
            }
        }
        let mut next = Registry(active, previous.1.clone());
        if let Some(root) = canonical.as_deref() {
            self.discovery.observe(root, config, previous, &mut next, kit.as_ref(), &mut pending);
        }
        migration::lock(&previous.1).defer_until_restart(pending);
        next
    }

    pub(crate) fn recognizes_discovered_source(&self, source: &Source) -> bool {
        self.discovery.recognizes(source)
    }

    pub(crate) fn effective_config<'a>(&self, requested: &'a Config, active: &Registry) -> Cow<'a, Config> {
        let expected = self.sources.iter()
            .filter(|(_, source)| active.fingerprint(source).is_some())
            .map(|(index, source)| (*index, source.fingerprint()));
        let manual_unchanged = java_sources(requested)
            .map(|(index, _, source)| (index, source.fingerprint())).eq(expected);
        if manual_unchanged && self.discovery.is_empty() {
            return Cow::Borrowed(requested);
        }
        let mut effective = requested.clone();
        if !manual_unchanged {
            effective.loadlist.retain(|source| java_provider_id(&source.api).is_none());
            for (index, source) in &self.sources {
                if source.enabled() && active.fingerprint(source).is_some() {
                    effective.loadlist.insert((*index).min(effective.loadlist.len()), source.clone());
                }
            }
        }
        self.discovery.apply(&mut effective, active);
        Cow::Owned(effective)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{profile::java_worker::JARS, test_suite::tempfile::tempdir};
    use serde_json::json;
    use std::fs;

    #[test]
    fn release_policy_defers_added_and_reenabled_sources() {
        let instance = tempdir().unwrap();
        let root = instance.path();
        fs::create_dir(root.join("JavaWorker")).unwrap();
        fs::create_dir(root.join("JavaProviders")).unwrap();
        let digest = "a".repeat(64);
        for jar in JARS {
            fs::write(root.join("JavaWorker").join(jar), b"fixture").unwrap();
        }
        fs::write(root.join("JavaWorker/approved.json"), json!({
            "schema": 1, "sha256": vec![&digest; JARS.len()],
        }).to_string()).unwrap();
        for id in ["first", "second"] {
            fs::write(root.join(format!("JavaProviders/{id}.jar")), b"fixture").unwrap();
            fs::write(root.join(format!("JavaProviders/{id}.json")), json!({
                "schema": 1, "format": "jar", "sha256": digest,
            }).to_string()).unwrap();
        }
        let initial = Config::parse(r#"{"loadlist":[{"name":"First","type":"java-provider:first"}]}"#).unwrap();
        let (mut release, old) = Release::start(root, &initial);
        let mut requested = Config::parse(r#"{"loadlist":[
            {"name":"Changed","type":"java-provider:first"},
            {"name":"Second","type":"java-provider:second"},
            {"name":"Game","type":"GameProfile"}]}"#).unwrap();
        let next = release.observe(root, &requested, &old);
        let effective = release.effective_config(&requested, &next);
        assert_eq!(old.scope(), next.scope());
        assert_eq!(effective.loadlist[0].name, "First");
        assert_eq!(effective.loadlist[1].api, "GameProfile");
        assert!(next.fingerprint(&requested.loadlist[1]).is_none());
        assert!(next.diagnostics().as_array().unwrap().iter().all(|row| row["restartRequired"] == true));

        requested.loadlist[0].options.insert("enabled".into(), json!(false));
        let withdrawn = release.observe(root, &requested, &next);
        next.retire_missing(&withdrawn);
        assert!(old.fingerprint(&initial.loadlist[0]).is_none());
        requested.loadlist[0].options.insert("enabled".into(), json!(true));
        let deferred = release.observe(root, &requested, &withdrawn);
        assert!(deferred.scope().is_empty());
        assert!(deferred.diagnostics().as_array().unwrap().iter().any(|row| {
            row["providerId"] == "first" && row["restartRequired"] == true
        }));

        let (_, restarted) = Release::start(root, &requested);
        assert!(restarted.fingerprint(&requested.loadlist[0]).is_some());
        assert!(restarted.fingerprint(&requested.loadlist[1]).is_some());
        requested.loadlist[0].options.insert("javaIsolation".into(), json!("restricted"));
        let (_, basic) = Release::start(root, &initial);
        let tightened = release.observe(root, &requested, &basic);
        basic.retire_missing(&tightened);
        assert!(basic.fingerprint(&initial.loadlist[0]).is_none());
    }
}
