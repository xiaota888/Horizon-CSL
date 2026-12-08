// SPDX-License-Identifier: GPL-3.0-only
use super::{Plan, Provider};
#[cfg(test)]
use super::{Kit, Registry};
#[cfg(test)]
use crate::config::{Config, java_provider_id};
use crate::error::{Error, Result};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
};

#[derive(Default)]
pub(super) struct Updates {
    candidates: BTreeMap<String, Candidate>,
    outcomes: BTreeMap<String, &'static str>,
    restart_required: BTreeSet<String>,
}

struct Candidate {
    provider: Arc<Provider>,
    ready: Receiver<Result<Vec<String>>>,
    failed: bool,
    selected: bool,
}

impl Drop for Candidate {
    fn drop(&mut self) {
        if !self.selected {
            self.provider.lease.revoked.store(true, Ordering::Release);
        }
    }
}

impl Updates {
    pub fn retain(&mut self, configured: &BTreeSet<String>) {
        self.candidates.retain(|id, _| configured.contains(id));
        self.outcomes.retain(|id, _| configured.contains(id));
    }

    pub fn clear_candidate(&mut self, id: &str) {
        self.candidates.remove(id);
    }

    pub fn note(&mut self, id: &str, outcome: &'static str) {
        self.outcomes.insert(id.into(), outcome);
    }

    pub fn ids(&self) -> impl Iterator<Item = &String> {
        self.outcomes.keys().chain(
            self.restart_required.iter().filter(|id| !self.outcomes.contains_key(*id))
        )
    }

    pub fn defer_until_restart(&mut self, pending: BTreeSet<String>) {
        for id in pending.difference(&self.restart_required) {
            log::warn!("Horizon CSL Java Provider {id} 的更新需要重启客户端后生效");
        }
        self.restart_required = pending;
    }

    pub fn restart_required(&self, id: &str) -> bool {
        self.restart_required.contains(id)
    }

    pub fn outcome(&self, id: &str) -> &'static str {
        self.outcomes.get(id).copied().unwrap_or("none")
    }

    pub fn select(&mut self, id: &str, current: &Arc<Provider>, plan: Plan) -> Arc<Provider> {
        if self
            .candidates
            .get(id)
            .is_none_or(|candidate| candidate.provider.plan.as_ref() != &plan)
        {
            self.clear_candidate(id);
            let provider = Arc::new(Provider::new(id, plan));
            let checking = provider.clone();
            let (send, ready) = mpsc::sync_channel(1);
            let started = std::thread::Builder::new()
                .name("CSL Java update".into())
                .spawn(move || {
                    let reply =
                        checking.call("HEALTH", Vec::new(), &Arc::new(AtomicBool::new(false)));
                    let _ = send.send(reply);
                });
            self.candidates.insert(
                id.into(),
                Candidate {
                    provider,
                    ready,
                    failed: started.is_err(),
                    selected: false,
                },
            );
            self.note(
                id,
                if started.is_ok() {
                    "checking"
                } else {
                    "preflight_start_failed"
                },
            );
        }
        let candidate = self.candidates.get_mut(id).expect("registered candidate");
        if candidate.failed {
            return current.clone();
        }
        match candidate.ready.try_recv() {
            Err(TryRecvError::Empty) => current.clone(),
            Ok(Ok(fields)) if fields == ["ready"] && candidate.provider.lease.running() => {
                candidate.selected = true;
                let provider = candidate.provider.clone();
                self.clear_candidate(id);
                self.note(id, "validated");
                provider
            }
            other => {
                let code = match other {
                    Ok(Err(error)) => error_code(&error),
                    _ => "unhealthy_candidate",
                };
                candidate.failed = true;
                candidate
                    .provider
                    .lease
                    .revoked
                    .store(true, Ordering::Release);
                self.note(id, code);
                current.clone()
            }
        }
    }
}

#[cfg(test)]
impl Registry {
    /// Re-read the installation on the loader thread before entering the
    /// publish barrier. A removed approval is a revocation, not a rollback.
    pub(crate) fn confirm_candidate_approvals(&mut self, previous: &Self, config: &Config) {
        self.confirm_candidates(previous, |id, provider| {
            let root = &provider.plan.root;
            let approval = root.join(format!("JavaProviders/{id}.json"));
            if !approval.is_file() {
                return Confirmation::Revoke;
            }
            let kit = crate::profile::resolver::local(root, "JavaWorker/approved.json", 4096)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Kit>(&bytes).ok())
                .filter(|kit| kit.schema == 1);
            let Some(kit) = kit else {
                return Confirmation::Revoke;
            };
            let Some(source) = config
                .loadlist
                .iter()
                .find(|source| source.enabled() && java_provider_id(&source.api) == Some(id))
            else {
                return Confirmation::Revoke;
            };
            match Plan::load(root, id, source, &kit) {
                Ok(plan) if &plan == provider.plan.as_ref() => Confirmation::Keep,
                _ => Confirmation::Rollback("approval_changed_before_commit"),
            }
        });
    }

    /// The publish barrier must only do an in-memory status and native process
    /// check. Failed candidates leave the old generation published.
    pub(crate) fn confirm_candidate_liveness(&mut self, previous: &Self) {
        self.confirm_candidates(previous, |_, provider| {
            if provider.lease.running() {
                Confirmation::Keep
            } else {
                Confirmation::Rollback("unhealthy_candidate")
            }
        });
    }

    fn confirm_candidates(
        &mut self,
        previous: &Self,
        confirm: impl Fn(&str, &Provider) -> Confirmation,
    ) {
        let mut updates = lock(&self.1);
        self.0.retain(|id, provider| {
            let Some(old) = previous.0.get(id) else {
                return true;
            };
            if Arc::ptr_eq(old, provider) || updates.outcome(id) != "validated" {
                return true;
            }
            match confirm(id, provider) {
                Confirmation::Keep => true,
                Confirmation::Rollback(reason) => {
                    provider.lease.revoked.store(true, Ordering::Release);
                    updates.note(id, reason);
                    *provider = old.clone();
                    old.lease.active()
                }
                Confirmation::Revoke => {
                    provider.lease.revoked.store(true, Ordering::Release);
                    updates.note(id, "approval_removed");
                    false
                }
            }
        });
    }
}

#[cfg(test)]
enum Confirmation {
    Keep,
    Rollback(&'static str),
    Revoke,
}

/// Diagnostic strings use a fixed vocabulary and never return paths or provider messages.
pub(super) fn error_code(error: &Error) -> &'static str {
    let detail = error.to_string();
    for (needle, code) in [
        ("digest mismatch", "digest_mismatch"),
        ("dependency_conflict", "dependency_conflict"),
        ("dependency ", "dependency_error"),
        ("isolation/startup", "isolation_start_failed"),
        ("Java 21 executable not found", "missing_jdk"),
        ("unsupported Java Worker IPC", "incompatible_worker"),
        ("deadline exceeded", "timeout"),
        ("initialization", "initialization_failed"),
        ("registration", "registration_failed"),
        ("stdout closed", "worker_exited"),
        ("version directory", "unexpected_installation_entries"),
        ("approval", "approval_invalid"),
        ("lock schema", "lock_invalid"),
    ] {
        if detail.contains(needle) {
            return code;
        }
    }
    match error {
        Error::Io(_) | Error::NotFound => "file_unavailable",
        Error::Cancelled => "cancelled",
        Error::Json(_) => "invalid_json",
        _ => "worker_failed",
    }
}

pub(super) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}
