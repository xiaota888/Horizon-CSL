// SPDX-License-Identifier: GPL-3.0-only
//! Locally approved Java providers. Rust owns registration, revocation and publication.
mod process;
mod protocol;

use crate::{
    config::{Config, Source, java_provider_id},
    error::{Error, Result},
    profile::{Model, Profile},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, SyncSender, TrySendError},
    },
    time::{Duration, Instant, SystemTime},
};

type WorkerId = uuid::fmt::Simple;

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
    runtime: [Artifact; JARS.len()],
    archive: Artifact,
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

impl Plan {
    fn load(root: &Path, id: &str, source: &Source, kit: &Kit) -> Result<Self> {
        let approval: Approval = serde_json::from_slice(&super::resolver::local(
            root,
            &format!("JavaProviders/{id}.json"),
            4096,
        )?)?;
        if approval.schema != 1 || !matches!(approval.format.as_str(), "jar" | "zip") {
            return Err(Error::Invalid("unsupported Java Provider approval".into()));
        }
        let [worker, authlib, guava, commons] = JARS;
        let artifact = |name: &str, index: usize| {
            Artifact::new(
                root,
                format!("JavaWorker/{name}"),
                kit.sha256[index].clone(),
            )
        };
        Ok(Self {
            root: root.into(),
            source: source.fingerprint(),
            runtime: [
                artifact(worker, 0)?,
                artifact(authlib, 1)?,
                artifact(guava, 2)?,
                artifact(commons, 3)?,
            ],
            archive: Artifact::new(
                root,
                format!("JavaProviders/{id}.{}", approval.format),
                approval.sha256,
            )?,
        })
    }
}

#[derive(Default)]
pub(crate) struct Registry(BTreeMap<String, Arc<Provider>>);

impl Registry {
    pub(crate) fn refresh(root: &Path, config: &Config, previous: &Self) -> Self {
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
        let Ok(kit @ Kit { schema: 1, .. }) = kit else {
            return Self::default();
        };
        let mut seen = std::collections::HashSet::new();
        let mut result = BTreeMap::new();
        for (id, source) in sources {
            if !seen.insert(id) || result.len() == MAX_PROVIDERS {
                continue;
            }
            let plan = match Plan::load(&root, id, source, &kit) {
                Ok(plan) => plan,
                Err(error) => {
                    log::debug!("Java Provider {id} unavailable: {error}");
                    continue;
                }
            };
            let entry = previous
                .0
                .get(id)
                .filter(|entry| entry.plan.as_ref() == &plan && entry.lease.active())
                .cloned()
                .unwrap_or_else(|| Arc::new(Provider::new(id, plan)));
            result.insert(id.into(), entry);
        }
        Self(result)
    }

    pub(crate) fn retire_missing(&self, next: &Self) {
        for (id, entry) in &self.0 {
            if next
                .0
                .get(id)
                .is_none_or(|current| !Arc::ptr_eq(entry, current))
            {
                entry.lease.revoked.store(true, Ordering::Release);
            }
        }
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
            .filter(|entry| entry.plan.source == source.fingerprint() && entry.lease.active())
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
        let fields = self
            .provider(source)?
            .call("PROFILE", vec![uuid, name.into()], cancelled)?;
        match fields.as_slice() {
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
}

impl Lease {
    fn active(&self) -> bool {
        !self.revoked.load(Ordering::Acquire)
    }
}

struct Provider {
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
            plan: Arc::new(plan),
            lease: Arc::new(Lease {
                id: id.into(),
                generation,
                revoked: AtomicBool::new(false),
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
        let deadline = Instant::now() + Duration::from_secs(22);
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
