// SPDX-License-Identifier: GPL-3.0-only
//! Locally approved Java providers. Rust owns registration, revocation and publication.
mod discovery;
mod migration;
mod platform;
mod process;
mod protocol;
mod release;
mod scratch;
pub(crate) use scratch::recover as recover_scratch;
pub(crate) use release::Release;

use crate::{
    config::{Config, Source, java_provider_id},
    error::{Error, Result},
    profile::{Model, Profile},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, SyncSender, TrySendError},
    },
    time::{Duration, Instant, SystemTime},
};

type WorkerId = uuid::fmt::Simple;

fn decode_profile(fields: &[String]) -> Result<Profile> {
    match fields {
        [status] if status == "absent" => Err(Error::NotFound),
        [skin, cape, elytra, model] => Ok(Profile {
            skin: protocol::decode_text(skin, 8192)?.filter(|s| !s.is_empty()),
            cape: protocol::decode_text(cape, 8192)?.filter(|s| !s.is_empty()),
            elytra: protocol::decode_text(elytra, 8192)?.filter(|s| !s.is_empty()),
            model: match protocol::decode_text(model, 64)?.as_deref() {
                Some("slim") => Model::Slim,
                Some("classic" | "default") => Model::Classic,
                _ => Model::Auto,
            },
        }),
        _ => Err(Error::Invalid(
            "unexpected Java Worker Profile response".into(),
        )),
    }
}

const POLL: Duration = Duration::from_millis(20);
const MAX_PROVIDERS: usize = 8;
const JARS: [&str; 4] = [
    "worker.jar",
    "authlib.jar",
    "guava.jar",
    "commons-lang3.jar",
];

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Approval {
    schema: u32,
    format: String,
    sha256: String,
    version: Option<String>,
    #[serde(default)]
    discover: bool,
    java_isolation: Option<String>,
    #[serde(default)]
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Dependency {
    id: String,
    version: String,
    sha256: String,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Kit {
    schema: u32,
    sha256: [String; JARS.len()],
}

#[derive(PartialEq, Eq)]
struct Artifact {
    path: String,
    digest: String,
    stamp: (u64, SystemTime),
}

#[derive(PartialEq, Eq)]
struct Plan {
    root: PathBuf,
    source: [u8; 32],
    discovered: bool,
    runtime: [Artifact; JARS.len()],
    archive: Artifact,
    schema: u32,
    restricted: bool,
    version: Option<String>,
    dependencies: Vec<(Dependency, Artifact)>,
}

impl Artifact {
    fn new(root: &Path, path: String, digest: String) -> Result<Self> {
        if digest.len() != 64
            || !digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::Invalid("expected a lowercase SHA-256".into()));
        }
        let path_on_disk = root.join(&path).canonicalize()?;
        let metadata = path_on_disk.metadata()?;
        if !path_on_disk.starts_with(root)
            || !metadata.is_file()
            || metadata.len() > 32 * 1024 * 1024
        {
            return Err(Error::Security(
                "Java artifact is outside the approved root or size limit".into(),
            ));
        }
        Ok(Self {
            path,
            digest,
            stamp: (metadata.len(), metadata.modified()?),
        })
    }

    fn snapshot(&self, root: &Path, destination: &Path) -> Result<()> {
        let bytes = super::resolver::local(root, &self.path, 32 * 1024 * 1024)?;
        if format!("{:x}", Sha256::digest(&bytes)) != self.digest {
            return Err(Error::Security(format!(
                "Java artifact digest mismatch: {}",
                self.path
            )));
        }
        fs::write(destination, bytes)?;
        Ok(())
    }
}

fn valid_label(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && !value.ends_with('.')
        && !matches!(
            value
                .split('.')
                .next()
                .unwrap_or_default()
                .to_ascii_uppercase()
                .as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        )
}

impl Plan {
    fn restricted(source: &Source) -> Result<bool> {
        match source.options.get("javaIsolation") {
            None => Ok(false),
            Some(value) if value.as_str() == Some("basic") => Ok(false),
            Some(value) if value.as_str() == Some("restricted") => Ok(true),
            Some(_) => Err(Error::Invalid("unsupported Java isolation mode".into())),
        }
    }

    fn load(root: &Path, id: &str, source: &Source, kit: &Kit) -> Result<Self> {
        Self::load_installation(root, id, source, kit, false)
    }

    fn load_installation(root: &Path, id: &str, source: &Source, kit: &Kit, discovered: bool) -> Result<Self> {
        let approval: Approval = serde_json::from_slice(&super::resolver::local(
            root,
            &format!("JavaProviders/{id}.json"),
            4096,
        )?)?;
        if approval.discover != discovered
            || (discovered && approval.schema != 1)
            || (!discovered && approval.java_isolation.is_some())
            || !matches!(approval.schema, 1 | 2)
            || !matches!(approval.format.as_str(), "jar" | "zip")
        {
            return Err(Error::Invalid("unsupported Java Provider approval".into()));
        }
        let mut seen = BTreeSet::new();
        let mut digests = BTreeSet::from([approval.sha256.as_str()]);
        let mut dependencies = Vec::new();
        let archive_path = match (approval.schema, &approval.version) {
            (1, None) if approval.dependencies.is_empty() => {
                let folder = if discovered { "Plugins" } else { "JavaProviders" };
                let path = format!("{folder}/{id}.{}", approval.format);
                if discovered && root.join(&path).canonicalize()? != root.join(&path) {
                    return Err(Error::Security("discovered archive must be instance-local".into()));
                }
                path
            }
            (2, Some(version)) if valid_label(version) && approval.dependencies.len() <= 8 => {
                let directory = format!("JavaProviders/{id}/{version}");
                let installed_path = root.join(&directory);
                if installed_path.canonicalize()? != installed_path {
                    return Err(Error::Security(
                        "Java Provider version directory must be an instance-local directory"
                            .into(),
                    ));
                }
                let archive = format!("{directory}/provider.{}", approval.format);
                for dependency in &approval.dependencies {
                    if !valid_label(&dependency.id) || !valid_label(&dependency.version) {
                        return Err(Error::Invalid(
                            "invalid Java dependency identity or version".into(),
                        ));
                    }
                    if !seen.insert(dependency.id.to_ascii_lowercase()) {
                        return Err(Error::Invalid(
                            "duplicate or conflicting Java dependency ID".into(),
                        ));
                    }
                    if !digests.insert(&dependency.sha256) {
                        return Err(Error::Invalid("duplicate Java dependency digest".into()));
                    }
                    let path = format!("{directory}/{}.jar", dependency.sha256);
                    let artifact =
                        Artifact::new(root, path, dependency.sha256.clone()).map_err(|error| {
                            Error::Invalid(format!(
                                "dependency {} unavailable: {error}",
                                dependency.id
                            ))
                        })?;
                    dependencies.push(artifact);
                }
                let expected: BTreeSet<_> = std::iter::once(&archive)
                    .chain(dependencies.iter().map(|entry| &entry.path))
                    .filter_map(|path| Path::new(path).file_name())
                    .collect();
                let installed = fs::read_dir(root.join(directory))?
                    .map(|entry| {
                        let entry = entry?;
                        if !entry.file_type()?.is_file()
                            || entry.path().canonicalize()? != entry.path()
                        {
                            return Err(std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                "expected a regular locked artifact",
                            ));
                        }
                        Ok(entry.file_name())
                    })
                    .collect::<std::io::Result<BTreeSet<_>>>()?;
                if !installed
                    .iter()
                    .map(|entry| entry.as_os_str())
                    .eq(expected.into_iter())
                {
                    return Err(Error::Security(
                        "Java Provider version directory differs from its lock".into(),
                    ));
                }
                archive
            }
            _ => {
                return Err(Error::Invalid(
                    "invalid Java Provider lock schema, version or dependency count".into(),
                ));
            }
        };
        let [worker, authlib, guava, commons] = JARS;
        let artifact = |name: &str, index: usize| {
            Artifact::new(
                root,
                format!("JavaWorker/{name}"),
                kit.sha256[index].clone(),
            )
        };
        let restricted = if discovered {
            match approval.java_isolation.as_deref() {
                None | Some("basic") => false,
                Some("restricted") => true,
                _ => return Err(Error::Invalid("unsupported Java isolation mode".into())),
            }
        } else {
            Self::restricted(source)?
        };
        Ok(Self {
            root: root.into(),
            source: source.fingerprint(),
            discovered,
            runtime: [
                artifact(worker, 0)?,
                artifact(authlib, 1)?,
                artifact(guava, 2)?,
                artifact(commons, 3)?,
            ],
            archive: Artifact::new(root, archive_path, approval.sha256)?,
            schema: approval.schema,
            restricted,
            version: approval.version,
            dependencies: approval
                .dependencies
                .into_iter()
                .zip(dependencies)
                .collect(),
        })
    }
}

#[derive(Default)]
pub(crate) struct Registry(
    BTreeMap<String, Arc<Provider>>,
    Arc<Mutex<migration::Updates>>,
);

impl Registry {
    fn load_at_start(root: &Path, config: &Config) -> Self {
        Self::scan_installations(root, config, &Self::default())
    }

    #[cfg(test)]
    pub(crate) fn refresh(root: &Path, config: &Config, previous: &Self) -> Self {
        Self::scan_installations(root, config, previous)
    }

    fn scan_installations(root: &Path, config: &Config, previous: &Self) -> Self {
        let mut sources = config
            .loadlist
            .iter()
            .filter(|source| source.enabled())
            .filter_map(|source| java_provider_id(&source.api).map(|id| (id, source)))
            .peekable();
        if sources.peek().is_none() {
            return Self::default();
        }
        let Ok(root) = root.canonicalize() else {
            return Self::default();
        };
        let kit = super::resolver::local(&root, "JavaWorker/approved.json", 4096)
            .and_then(|bytes| serde_json::from_slice::<Kit>(&bytes).map_err(Error::from));
        let kit = kit.ok().filter(|kit| kit.schema == 1);
        let mut seen = std::collections::HashSet::new();
        let mut result = BTreeMap::new();
        let mut updates = migration::lock(&previous.1);
        let mut configured = BTreeSet::new();
        for (id, source) in sources {
            if seen.len() == MAX_PROVIDERS || !seen.insert(id.to_ascii_lowercase()) {
                continue;
            }
            configured.insert(id.to_owned());
            let Some(kit) = &kit else {
                updates.clear_candidate(id);
                updates.note(id, "worker_approval_unavailable");
                continue;
            };
            let current = previous.0.get(id).filter(|entry| {
                entry.plan.root == root
                    && entry.plan.source == source.fingerprint()
                    && entry.lease.active()
            });
            if !root.join(format!("JavaProviders/{id}.json")).exists() {
                updates.clear_candidate(id);
                updates.note(id, "approval_removed");
                continue;
            }
            let plan = match Plan::load(&root, id, source, kit) {
                Ok(plan) => plan,
                Err(error) => {
                    updates.clear_candidate(id);
                    updates.note(id, migration::error_code(&error));
                    if let Some(old) = current.filter(|entry| entry.plan.schema == 2) {
                        result.insert(id.into(), old.clone());
                    }
                    continue;
                }
            };
            let entry = match current {
                Some(old) if old.plan.as_ref() == &plan => {
                    updates.clear_candidate(id);
                    old.clone()
                }
                Some(old) if plan.schema == 2 => updates.select(id, old, plan),
                _ => {
                    updates.clear_candidate(id);
                    updates.note(id, "approved");
                    Arc::new(Provider::new(id, plan))
                }
            };
            result.insert(id.into(), entry);
        }
        updates.retain(&configured);
        drop(updates);
        Self(result, previous.1.clone())
    }

    pub(crate) fn retire_missing(&self, next: &Self) {
        let mut updates = migration::lock(&self.1);
        for (id, entry) in &self.0 {
            if next
                .0
                .get(id)
                .is_none_or(|current| !Arc::ptr_eq(entry, current))
            {
                entry.lease.revoked.store(true, Ordering::Release);
                let replacement = next.0.contains_key(id);
                let reason = if replacement {
                    "version_replaced"
                } else {
                    "approval_or_source_removed"
                };
                migration::lock(&entry.lease.status).revocation = Some(reason);
                if replacement {
                    updates.note(id, "committed");
                    if let Some(active) = next.0.get(id) {
                        migration::lock(&active.lease.status).revocation = Some(reason);
                    }
                } else {
                    updates.clear_candidate(id);
                    if updates.outcome(id) != "none" {
                        updates.note(id, "revoked");
                    }
                }
            }
        }
        if next.0.is_empty() && !Arc::ptr_eq(&self.1, &next.1) {
            updates.retain(&BTreeSet::new());
        }
    }

    pub(crate) fn diagnostics(&self) -> serde_json::Value {
        let updates = migration::lock(&self.1);
        let mut rows = Vec::new();
        for (id, provider) in &self.0 {
            let status = migration::lock(&provider.lease.status);
            let plan = &provider.plan;
            rows.push(serde_json::json!({
                "providerId": id,
                "archiveSha256": plan.archive.digest,
                "lockSchema": plan.schema,
                "version": plan.version,
                "dependencies": plan.dependencies.iter().map(|(dependency, _)| serde_json::json!({
                    "id":dependency.id,"version":dependency.version,"sha256":dependency.sha256
                })).collect::<Vec<_>>(),
                "generation": provider.lease.generation.to_string(),
                "workerId": status.worker,
                "approval": if provider.lease.active() { "approved" } else { "revoked" },
                "isolation": status.isolation,
                "fileIsolation": status.isolation.map(|mode| if mode == "restricted" { "landlock" } else { "unrestricted" }),
                "networkIsolation": status.network,
                "processIsolation": status.process,
                "quota": status.quota,
                "processTree": status.tree,
                "lastIsolationFailure": status.isolation_error,
                "startupStageMillis": status.staging_ms,
                "startupCreateMillis": status.create_ms,
                "startupHelloMillis": status.hello_ms,
                "startupResult": status.startup_result,
                "isolationOsError": status.isolation_os_error,
                "workerState": status.state,
                "lastError": status.error,
                "lastStartUnixSeconds": status.started,
                "lastRevocation": status.revocation,
                "migration": updates.outcome(id),
                "restartRequired": updates.restart_required(id),
            }));
        }
        for id in updates.ids() {
            if !self.0.contains_key(id) {
                let outcome = updates.outcome(id);
                rows.push(serde_json::json!({
                    "providerId": id, "approval": "unavailable", "migration": outcome,
                    "restartRequired": updates.restart_required(id),
                    "lastRevocation": (outcome == "revoked").then_some("approval_or_source_removed"),
                }));
            }
        }
        serde_json::Value::Array(rows)
    }

    pub(crate) fn scope(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let mut hash = Sha256::new();
        for entry in self.0.values() {
            hash.update(entry.fingerprint);
        }
        format!(":java-providers:{:x}", hash.finalize())
    }

    pub(crate) fn fingerprint(&self, source: &Source) -> Option<[u8; 32]> {
        self.provider(source).ok().map(|entry| entry.fingerprint)
    }

    pub(crate) fn has_retired(&self) -> bool {
        self.0.values().any(|entry| !entry.lease.active())
    }

    fn provider(&self, source: &Source) -> Result<&Provider> {
        let id = java_provider_id(&source.api)
            .ok_or_else(|| Error::Invalid("invalid Java Provider ID".into()))?;
        self.0
            .get(id)
            .filter(|entry| entry.lease.active() && if entry.plan.discovered {
                migration::lock(&entry.discovery_sources).contains(&source.fingerprint())
            } else {
                entry.plan.source == source.fingerprint()
            })
            .map(Arc::as_ref)
            .ok_or_else(|| Error::Network(format!("Java Provider {id} unavailable or revoked")))
    }

    pub(super) fn profile(
        &self,
        source: &Source,
        name: &str,
        id: u128,
        cancelled: &Arc<AtomicBool>,
    ) -> Result<Profile> {
        if name.is_empty()
            || name.len() > 16
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(Error::Invalid("invalid Java GameProfile name".into()));
        }
        let uuid = uuid::Uuid::from_u128(id).hyphenated().to_string();
        let provider = self.provider(source)?;
        let mut args = vec![uuid, name.into()];
        let op = if provider.plan.discovered {
            discovery::site_args(source, &mut args)?;
            "PROFILE_SITE"
        } else {
            "PROFILE"
        };
        let request_id = crate::horizon::diagnostics::java_profile_request(&provider.lease.id, op);
        let response = provider.call(op, args, cancelled).and_then(|fields| decode_profile(&fields));
        if let Some(request_id) = request_id {
            crate::horizon::diagnostics::java_profile_response(
                request_id, &provider.lease.id, op, &response,
            );
        }
        response
    }

    pub(super) fn resource(
        &self,
        source: &Source,
        path: &str,
        cancelled: &Arc<AtomicBool>,
    ) -> Result<Vec<u8>> {
        if path.is_empty()
            || path.len() > 256
            || !path.split('/').all(|part| {
                !matches!(part, "" | "." | "..")
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
        {
            return Err(Error::Invalid("invalid Java Provider archive entry".into()));
        }
        let fields = self
            .provider(source)?
            .call("RESOURCE", vec![path.into()], cancelled)?;
        match fields.as_slice() {
            [data] => protocol::decode_bytes(data, protocol::MAX_RESOURCE),
            _ => Err(Error::Invalid(
                "unexpected Java Worker resource response".into(),
            )),
        }
    }
}

struct Lease {
    id: String,
    generation: WorkerId,
    revoked: AtomicBool,
    status: Mutex<WorkerStatus>,
}

#[derive(Default)]
struct WorkerStatus {
    worker: Option<String>,
    liveness: Option<platform::Liveness>,
    worker_pipe: Option<Arc<AtomicBool>>,
    isolation: Option<&'static str>,
    network: Option<&'static str>,
    process: Option<&'static str>,
    quota: Option<&'static str>,
    tree: Option<&'static str>,
    isolation_error: Option<&'static str>,
    isolation_os_error: Option<i32>,
    staging_ms: Option<u64>,
    create_ms: Option<u64>,
    hello_ms: Option<u64>,
    startup_result: Option<&'static str>,
    state: Option<&'static str>,
    error: Option<&'static str>,
    started: Option<u64>,
    revocation: Option<&'static str>,
}

impl Lease {
    fn running(&self) -> bool {
        let status = migration::lock(&self.status);
        self.active()
            && status.state == Some("running")
            && status
                .worker_pipe
                .as_ref()
                .is_some_and(|pipe| pipe.load(Ordering::Acquire))
            && status
                .liveness
                .as_ref()
                .is_some_and(platform::Liveness::alive)
    }

    fn failed(&self, error: &Error) {
        migration::lock(&self.status).error = Some(migration::error_code(error));
    }

    fn active(&self) -> bool {
        !self.revoked.load(Ordering::Acquire)
    }
}

struct Provider {
    discovery_sources: Mutex<BTreeSet<[u8; 32]>>,
    plan: Arc<Plan>,
    lease: Arc<Lease>,
    fingerprint: [u8; 32],
    busy: Arc<AtomicBool>,
    mailbox: OnceLock<std::result::Result<SyncSender<Request>, String>>,
}

struct Request {
    op: &'static str,
    args: Vec<String>,
    answer: SyncSender<Result<Vec<String>>>,
    cancelled: Arc<AtomicBool>,
    _permit: Permit,
}

struct Permit(Arc<AtomicBool>);

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl Provider {
    fn new(id: &str, plan: Plan) -> Self {
        let generation = uuid::Uuid::new_v4().simple();
        let mut hash = Sha256::new();
        hash.update(plan.source);
        hash.update(generation.as_uuid().as_bytes());
        Self {
            discovery_sources: Mutex::default(),
            plan: Arc::new(plan),
            lease: Arc::new(Lease {
                id: id.into(),
                generation,
                revoked: AtomicBool::new(false),
                status: Mutex::new(WorkerStatus {
                    state: Some("idle"),
                    ..Default::default()
                }),
            }),
            fingerprint: hash.finalize().into(),
            busy: Arc::new(AtomicBool::new(false)),
            mailbox: OnceLock::new(),
        }
    }

    fn call(
        &self,
        op: &'static str,
        args: Vec<String>,
        cancelled: &Arc<AtomicBool>,
    ) -> Result<Vec<String>> {
        if !self.lease.active() || cancelled.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        if self.busy.swap(true, Ordering::AcqRel) {
            return Err(Error::Network(format!(
                "Java Provider {} busy",
                self.lease.id
            )));
        }
        let permit = Permit(self.busy.clone());
        let sender = self
            .mailbox
            .get_or_init(|| {
                // A single active request per Provider. Backpressure lets Rust try the next source.
                let (send, receive) = mpsc::sync_channel(1);
                let lease = self.lease.clone();
                let plan = self.plan.clone();
                std::thread::Builder::new()
                    .name(format!("CSL Java {}", lease.id))
                    .spawn(move || process::supervise(&lease, &plan, receive))
                    .map_err(|e| e.to_string())?;
                Ok(send)
            })
            .as_ref()
            .map_err(|e| {
                Error::Network(format!("Java Provider {} supervisor: {e}", self.lease.id))
            })?;
        let (answer, receive) = mpsc::sync_channel(1);
        sender
            .try_send(Request {
                op,
                args,
                answer,
                cancelled: cancelled.clone(),
                _permit: permit,
            })
            .map_err(|error| {
                let reason = match error {
                    TrySendError::Full(_) => "busy",
                    TrySendError::Disconnected(_) => "retired",
                };
                Error::Network(format!("Java Provider {} {reason}", self.lease.id))
            })?;
        // The caller stays bounded even if an OS process creation or I/O hangs.
        let deadline = Instant::now() + Duration::from_secs(34);
        loop {
            let response = receive.recv_timeout(POLL);
            if !self.lease.active() || cancelled.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            match response {
                Ok(response) => return response,
                Err(RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
                Err(_) => {
                    return Err(Error::Network(format!(
                        "Java Provider {} response unavailable",
                        self.lease.id
                    )));
                }
            }
        }
    }
}

impl Drop for Provider {
    fn drop(&mut self) {
        self.lease.revoked.store(true, Ordering::Release);
    }
}
