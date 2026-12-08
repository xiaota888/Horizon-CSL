// SPDX-License-Identifier: GPL-3.0-only
use super::{Approval, Kit, MAX_PROVIDERS, Plan, Provider, Registry, migration, protocol};
use crate::{
    config::{Config, Source, builtin_source_priority, java_provider_id},
    error::{Error, Result},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::{Arc, atomic::{AtomicBool, Ordering}},
};

const MAX_DIRECTORY_ENTRIES: usize = 2048;
const MAX_DEFAULTS: usize = 32;
const MAX_SOURCES: usize = 256;
const OPTIONS: [&str; 9] = [
    "userAgent", "apiRoot", "sessionRoot", "root", "checkPNG", "skin", "model", "cape", "elytra",
];

#[derive(Default)]
pub(super) struct Discovery {
    bindings: BTreeMap<[u8; 32], Binding>,
    known_sites: BTreeSet<(String, String)>,
    retired_sources: BTreeSet<[u8; 32]>,
}

type Fingerprint = [u8; 32];

struct Binding {
    provider_id: String,
    options_key: Fingerprint,
    effective: Source,
}

fn options_key(source: &Source) -> Fingerprint {
    // 只有传给 Java Loader 的普通选项可以等待重启，启用和隔离设置仍参与匹配。
    let mut identity = source.clone();
    for key in OPTIONS {
        identity.options.remove(key);
    }
    identity.fingerprint()
}

struct Defaults {
    loader: String,
    sites: Vec<(String, i32)>,
}

fn label(field: &str) -> Result<String> {
    protocol::decode_text(field, 100)?
        .filter(|text| !text.trim().is_empty() && !text.chars().any(char::is_control))
        .ok_or_else(|| Error::Invalid("invalid Java discovery label".into()))
}

fn defaults(fields: &[String]) -> Result<Defaults> {
    let [loader, entries @ ..] = fields else {
        return Err(Error::Invalid("missing Java discovery defaults".into()));
    };
    if entries.is_empty() || entries.len() % 2 != 0 || entries.len() / 2 > MAX_DEFAULTS {
        return Err(Error::Invalid("invalid Java discovery default count".into()));
    }
    let mut names = BTreeSet::new();
    let mut sites = Vec::new();
    for pair in entries.chunks_exact(2) {
        let name = label(&pair[0])?;
        let priority = pair[1].parse::<i32>()
            .map_err(|_| Error::Invalid("invalid Java discovery priority".into()))?;
        if !names.insert(name.clone()) {
            return Err(Error::Invalid("repeated Java discovery name".into()));
        }
        sites.push((name, priority));
    }
    Ok(Defaults { loader: label(loader)?, sites })
}

fn builtin_loader(loader: &str) -> bool {
    matches!(loader.to_ascii_lowercase().as_str(),
        "gameprofile" | "mojangapi" | "legacy" | "customskinapi" | "customskinapiplus"
        | "uniskinapi" | "elybyapi" | "minecraftcapesapi" | "wynntilsapi")
        || loader.to_ascii_lowercase().starts_with("java-provider:")
        || loader.to_ascii_lowercase().starts_with("provider:")
}

fn instance_files(root: &Path, folder: &str) -> Option<Vec<String>> {
    let directory = root.join(folder);
    if directory.canonicalize().ok().as_ref() != Some(&directory) {
        return Some(Vec::new());
    }
    let entries = fs::read_dir(directory).ok()?;
    let mut names = Vec::new();
    for (index, entry) in entries.enumerate() {
        if index == MAX_DIRECTORY_ENTRIES {
            log::warn!("Horizon CSL {folder} 目录超过扫描上限");
            return None;
        }
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        if let Ok(name) = entry.file_name().into_string() {
            names.push(name);
        }
    }
    Some(names)
}

fn installations(names: Vec<String>) -> BTreeMap<String, Vec<String>> {
    let mut files = BTreeMap::<String, Vec<String>>::new();
    for name in names {
        let Some((stem, extension)) = name.rsplit_once('.') else { continue };
        if !matches!(extension.to_ascii_lowercase().as_str(), "jar" | "zip") {
            continue;
        }
        let id = stem.to_ascii_lowercase();
        if super::valid_label(&id) && java_provider_id(&format!("java-provider:{id}")).is_some() {
            files.entry(id).or_default().push(name);
        }
    }
    files
}

fn approval_path(id: &str) -> String {
    format!("JavaProviders/{id}.json")
}

fn report_missing_archives(root: &Path, files: &BTreeMap<String, Vec<String>>) {
    for name in instance_files(root, "JavaProviders").unwrap_or_default() {
        let Some(id) = name.strip_suffix(".json").filter(|id| super::valid_label(id)) else {
            continue;
        };
        if files.contains_key(id) {
            continue;
        }
        let approval = super::super::resolver::local(root, &approval_path(id), 4096)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Approval>(&bytes).ok());
        if approval.is_some_and(|approval| {
            approval.discover && approval.schema == 1
                && matches!(approval.format.as_str(), "jar" | "zip")
        }) {
            log::warn!("Horizon CSL Java 插件 {id} 的归档缺失");
        }
    }
}

fn manual_ids(config: &Config) -> BTreeSet<&str> {
    config.loadlist.iter().filter_map(|source| java_provider_id(&source.api)).collect()
}

impl Discovery {
    pub(super) fn start(
        root: &Path,
        config: &mut Config,
        fresh: bool,
        registry: &mut Registry,
        kit: &Kit,
        cancelled: &Arc<AtomicBool>,
    ) -> Self {
        let mut result = Self::default();
        if !fresh && !config.loadlist.iter().any(|source| {
            !builtin_loader(&source.api)
                && source.options.get("enabled").and_then(|value| value.as_bool()) != Some(false)
        }) {
            return result;
        }

        let manual = manual_ids(config);
        let mut available = Vec::new();
        let mut attempted = 0;
        let Some(names) = instance_files(root, "Plugins") else {
            return result;
        };
        let files_by_id = installations(names);
        report_missing_archives(root, &files_by_id);
        for (id, files) in files_by_id {
            if cancelled.load(Ordering::Acquire) || attempted + registry.0.len() >= MAX_PROVIDERS {
                break;
            }
            if manual.contains(id.as_str()) || files.len() != 1 {
                continue;
            }
            let anchor = Source { name: id.clone(), api: format!("java-provider:{id}"), options: Default::default() };
            let plan = match Plan::load_installation(root, &id, &anchor, kit, true) {
                Ok(plan) => plan,
                Err(_) => {
                    report_unavailable(root, &id, &format!("Plugins/{}", files[0]));
                    continue;
                }
            };
            if Path::new(&plan.archive.path).file_name().and_then(|name| name.to_str()) != Some(&files[0]) {
                continue;
            }
            attempted += 1;
            let provider = Provider::new(&id, plan);
            match provider.call("DEFAULTS", vec![], cancelled).and_then(|fields| defaults(&fields)) {
                Ok(defaults) if !builtin_loader(&defaults.loader) => available.push((id, provider, defaults)),
                Ok(_) => log::warn!("Horizon CSL Java 插件 {id} 的 Loader 与保留类型冲突"),
                Err(_) => log::warn!("Horizon CSL Java 插件 {id} 的默认条目发现失败"),
            }
        }
        let mut loader_counts = BTreeMap::new();
        for (_, _, metadata) in &available {
            *loader_counts.entry(metadata.loader.to_ascii_lowercase()).or_insert(0) += 1;
        }
        let mut name_counts = BTreeMap::new();
        for (_, _, metadata) in &available {
            if loader_counts[&metadata.loader.to_ascii_lowercase()] == 1 {
                for (name, _) in &metadata.sites {
                    *name_counts.entry(name.clone()).or_insert(0) += 1;
                }
            }
        }
        let mut generated = Vec::new();
        let mut claimed_names: BTreeSet<_> = config.loadlist.iter().map(|s| s.name.clone()).collect();
        for (id, mut provider, metadata) in available {
            let loader = metadata.loader;
            if loader_counts[&loader.to_ascii_lowercase()] != 1 {
                log::warn!("Horizon CSL Java 插件 {id} 的 Loader 名称有冲突");
                continue;
            }
            for (name, priority) in metadata.sites {
                result.known_sites.insert((name.clone(), loader.to_ascii_lowercase()));
                let existing = config.loadlist.iter().filter(|source| {
                    source.name == name && (source.api.eq_ignore_ascii_case(&loader)
                        || (source.api.is_empty() && name_counts[&name] == 1))
                });
                for raw in existing {
                    if raw.options.get("enabled").and_then(|value| value.as_bool()) == Some(false)
                        || Plan::restricted(raw).map_or(true, |required| required && !provider.plan.restricted)
                    {
                        continue;
                    }
                    result.bind(&id, &loader, raw, &mut provider);
                }
                if fresh && config.loadlist.len() + generated.len() < MAX_SOURCES
                    && name_counts[&name] == 1 && claimed_names.insert(name.clone())
                {
                    let raw = Source { name, api: loader.clone(), options: Default::default() };
                    result.bind(&id, &loader, &raw, &mut provider);
                    generated.push((priority, raw));
                }
            }
            if !migration::lock(&provider.discovery_sources).is_empty() {
                registry.0.insert(id, Arc::new(provider));
            }
        }
        if !generated.is_empty() {
            // Existing built-ins win equal priorities. Stable sort preserves discovery order.
            let builtin_count = Config::default().loadlist.len();
            let prefix = config.loadlist.len().saturating_sub(builtin_count);
            generated.sort_by_key(|(priority, _)| *priority);
            let tail = config.loadlist.split_off(prefix);
            let mut added = generated.into_iter().peekable();
            for source in tail {
                let priority = builtin_source_priority(&source.name).unwrap_or(i32::MIN);
                while let Some((_, source)) = added.next_if(|(next, _)| *next < priority) {
                    config.loadlist.push(source);
                }
                config.loadlist.push(source);
            }
            config.loadlist.extend(added.map(|(_, source)| source));
        }
        result
    }

    fn bind(&mut self, id: &str, loader: &str, raw: &Source, provider: &mut Provider) {
        let mut effective = raw.clone();
        effective.api = format!("java-provider:{id}");
        effective.options.insert("javaDiscoveryLoader".into(), loader.into());
        if site_args(&effective, &mut Vec::new()).is_ok() {
            provider.discovery_sources.get_mut().expect("unshared discovery set")
                .insert(effective.fingerprint());
            self.bindings.insert(raw.fingerprint(), Binding {
                provider_id: id.to_owned(), options_key: options_key(raw), effective,
            });
        }
    }

    fn matched_rows(&self, config: &Config) -> BTreeMap<Fingerprint, Fingerprint> {
        let mut exact = BTreeSet::new();
        let mut rows_by_key = BTreeMap::<Fingerprint, Option<Fingerprint>>::new();
        for source in &config.loadlist {
            let fingerprint = source.fingerprint();
            exact.insert(fingerprint);
            rows_by_key.entry(options_key(source)).and_modify(|row| *row = None)
                .or_insert(Some(fingerprint));
        }
        let mut bindings_per_key = BTreeMap::<Fingerprint, usize>::new();
        for binding in self.bindings.values() {
            *bindings_per_key.entry(binding.options_key).or_default() += 1;
        }
        self.bindings.iter().filter_map(|(&raw, binding)| {
            if exact.contains(&raw) {
                return Some((raw, raw));
            }
            if bindings_per_key[&binding.options_key] != 1 {
                return None;
            }
            let edited = rows_by_key.get(&binding.options_key).copied().flatten()?;
            Some((raw, edited))
        }).collect()
    }

    pub(super) fn apply(&self, config: &mut Config, registry: &Registry) {
        let active_rows: BTreeMap<_, _> = self.matched_rows(config).into_iter()
            .map(|(raw, requested)| (requested, &self.bindings[&raw].effective)).collect();
        config.loadlist.retain_mut(|source| {
            let fingerprint = source.fingerprint();
            if self.retired_sources.contains(&fingerprint) {
                // 撤权后原配置仍保留，运行视图不再把该条目交给普通来源解析。
                return false;
            }
            if let Some(&effective) = active_rows.get(&fingerprint)
                && registry.fingerprint(effective).is_some()
            {
                *source = effective.clone();
            }
            true
        });
    }

    pub(super) fn recognizes(&self, source: &Source) -> bool {
        self.known_sites.contains(&(source.name.clone(), source.api.to_ascii_lowercase())) || {
            let fingerprint = source.fingerprint();
            self.bindings.contains_key(&fingerprint) || self.retired_sources.contains(&fingerprint)
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.bindings.is_empty() && self.retired_sources.is_empty()
    }

    pub(super) fn observe(
        &mut self,
        root: &Path,
        requested: &Config,
        previous: &Registry,
        next: &mut Registry,
        kit: Option<&Kit>,
        pending: &mut BTreeSet<String>,
    ) {
        if self.bindings.is_empty() {
            return;
        }
        let mut live = BTreeMap::new();
        let mut fingerprints = BTreeMap::<String, BTreeSet<_>>::new();
        let requested_rows = self.matched_rows(requested);
        let manual = manual_ids(requested);
        self.bindings.retain(|raw, binding| {
            let id = &binding.provider_id;
            let Some(provider) = previous.0.get(id).filter(|p| p.plan.discovered && p.lease.active()) else {
                self.retired_sources.insert(*raw);
                self.retired_sources.extend(requested_rows.get(raw).copied());
                return false;
            };
            let valid = *live.entry(id.clone()).or_insert_with(|| {
                let anchor = Source {
                    name: id.clone(), api: format!("java-provider:{id}"), options: Default::default(),
                };
                let valid = !manual.contains(id.as_str()) && kit.is_some_and(|kit| {
                    Plan::load_installation(root, id, &anchor, kit, true)
                        .is_ok_and(|plan| plan == *provider.plan)
                });
                if !valid {
                    report_unavailable(root, id, &provider.plan.archive.path);
                }
                valid
            });
            if let Some(requested) = requested_rows.get(raw).filter(|_| valid) {
                next.0.insert(id.clone(), provider.clone());
                fingerprints.entry(id.clone()).or_default().insert(binding.effective.fingerprint());
                if requested != raw {
                    pending.insert(id.clone());
                }
                true
            } else {
                self.retired_sources.insert(*raw);
                self.retired_sources.extend(requested_rows.get(raw).copied());
                false
            }
        });
        for (id, _) in live {
            if let Some(provider) = previous.0.get(&id) {
                *migration::lock(&provider.discovery_sources) = fingerprints.remove(&id).unwrap_or_default();
            }
        }
    }
}

fn report_unavailable(root: &Path, id: &str, archive: &str) {
    let missing = |relative: &str| root.join(relative).try_exists().is_ok_and(|exists| !exists);
    let reason = if missing(archive) {
        "归档缺失"
    } else if missing(&approval_path(id)) {
        "审批缺失或已撤回"
    } else {
        "审批或归档校验失败，或变更需重启"
    };
    log::warn!("Horizon CSL Java 插件 {id} 的{reason}");
}

pub(super) fn site_args(source: &Source, args: &mut Vec<String>) -> Result<()> {
    let loader = source.text("javaDiscoveryLoader").ok_or_else(|| Error::Invalid("missing Java discovery loader".into()))?;
    args.push(STANDARD.encode(&source.name));
    args.push(STANDARD.encode(loader));
    for key in OPTIONS {
        let field = match source.options.get(key) {
            None => "-".into(),
            Some(value) if value.is_null() => "~".into(),
            Some(value) if key == "checkPNG" && value.is_boolean() => value.to_string(),
            Some(value) if key != "checkPNG" && value.as_str().is_some_and(|text| text.len() <= 1024) =>
                STANDARD.encode(value.as_str().unwrap()),
            _ => return Err(Error::Invalid("invalid Java discovery site option".into())),
        };
        args.push(field);
    }
    Ok(())
}
