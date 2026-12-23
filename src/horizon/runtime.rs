// SPDX-License-Identifier: GPL-3.0-only
use super::state::{Change, LoadResult};
use super::{Identity, Ready, Texture};
use crate::{
    config::{Config, ConfigStore},
    error::{Error, Result},
    profile::{Model, java_worker, resolver::Resolver},
    security::Policy,
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock, RwLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[cfg(test)]
#[path = "runtime_regression_tests.rs"]
mod regression_tests;

#[cfg(test)]
#[path = "java_worker_tests.rs"]
mod java_worker_tests;

#[cfg(all(test, any(windows, target_os = "linux")))]
#[path = "java_security_tests.rs"]
mod java_security_tests;

static ACTIVE: OnceLock<Mutex<Option<Runtime>>> = OnceLock::new();
static POLICY_FRAME: Mutex<()> = Mutex::new(());

/// 配置代次发布与游戏线程的纹理应用共用边界，避免旧快照跨代次写入模型。
pub fn policy_frame() -> std::sync::MutexGuard<'static, ()> {
    POLICY_FRAME.lock().unwrap_or_else(|error| error.into_inner())
}
struct Record {
    ready: Option<Ready>,
    pending: bool,
    last: Instant,
    generation: u64,
    ticket: u64,
    failure: Option<String>,
    seen: Instant,
    uuid_retry_after: Duration,
    task: Option<Arc<AtomicBool>>,
}
impl Record {
    fn cancel_task(&mut self) {
        if let Some(task) = self.task.take() {
            task.store(true, Ordering::Release);
        }
    }

    fn refresh_settings(&mut self, id: &Identity, settings: &Settings, now: Instant) {
        if self.generation == settings.generation {
            return;
        }
        self.cancel_task();
        self.generation = settings.generation;
        self.pending = false;
        self.ticket = 0;
        self.last = now;
        self.uuid_retry_after = Duration::ZERO;
        if let Some(ready) = &mut self.ready {
            let removed = settings.revalidate(ready);
            if removed.into_iter().any(|slot| slot) {
                super::diagnostics::event(|| serde_json::json!({
                    "event": "texture_policy_retired", "uuid": format!("{:032x}", id.uuid),
                    "generation": settings.generation, "skin": removed[0],
                    "cape": removed[1], "elytra": removed[2]
                }));
            }
        }
    }

    fn due(&self, now: Instant, ttl: u64, uuid_only: bool) -> bool {
        let interval = if uuid_only {
            self.uuid_retry_after
        } else {
            Duration::from_secs(ttl)
        };
        !self.pending && (self.ticket == 0 || now.duration_since(self.last) >= interval)
    }

    fn accepts(&self, id: &Identity, generation: u64, ticket: u64, current_epoch: u64) -> bool {
        id.epoch == current_epoch
            && self.generation == generation
            && self.ticket == ticket
            && self.pending
    }

    fn keep_head_until_evicted(&self, is_head: bool, force_update: bool) -> bool {
        is_head
            && !force_update
            && self.ticket != 0
            && self.failure.is_none()
            && self
                .ready
                .as_ref()
                .is_some_and(|ready| ready.skin.as_ref().is_some() && ready.failures[0].is_none())
    }
}
impl Drop for Record {
    fn drop(&mut self) {
        self.cancel_task();
    }
}

fn uuid_retry_after(result: &LoadResult<Ready>, ttl: u64) -> Duration {
    let seconds = match result {
        LoadResult::NetworkFailure(_) => 30,
        LoadResult::ProfileFailure(_) => 120,
        LoadResult::NoTextures => 300,
        LoadResult::Textures(r) => match &r.failures[0] {
            Some(super::state::TextureFailure::Network(_)) => 30,
            Some(super::state::TextureFailure::Profile(_) | super::state::TextureFailure::Policy(_)) => 120,
            None if matches!(r.skin, Change::Clear) => 300,
            None => ttl.max(60),
        },
    };
    Duration::from_secs(seconds)
}
const MAX_PLAYERS: usize = 512;
const MAX_HEADS: usize = 256;
const RETRY_DELAY: Duration = Duration::from_secs(2);

// 前排保留本机和可见实体，超出预算时每轮只替换尾部的一小批。
#[derive(Default)]
struct RosterWindow {
    offset: usize,
    changed: Option<Instant>,
}

impl RosterWindow {
    fn select(&mut self, players: &mut Vec<Identity>, now: Instant) {
        if players.len() <= MAX_PLAYERS {
            *self = Self::default();
            return;
        }
        const BATCH: usize = 32;
        let tail = &mut players[MAX_PLAYERS - BATCH..];
        if now.duration_since(*self.changed.get_or_insert(now)) >= Duration::from_secs(5) {
            self.offset = (self.offset + BATCH) % tail.len();
            self.changed = Some(now);
        }
        self.offset %= tail.len();
        tail.rotate_left(self.offset);
        players.truncate(MAX_PLAYERS);
    }
}

fn initial_player(identity: &Identity) -> Option<Ready> {
    if !identity.player {
        return None;
    }
    let mut ready = Ready::empty(identity.uuid, 2);
    // 没有服务器资料的首次等待保留宿主结果。发生换版或属性待验证时必须隔离旧槽。
    if identity.revision == 0 && identity.texture_property.is_none() {
        ready.skin = Change::Keep;
        ready.cape = Change::Keep;
        ready.elytra = Change::Keep;
    }
    Some(ready)
}

struct Runtime {
    loader: std::thread::JoinHandle<()>,
    retry_after: Option<Instant>,
    roster: RosterWindow,
    root: PathBuf,
    jobs: mpsc::SyncSender<Job>,
    answers: mpsc::Receiver<(Identity, u64, u64, u64, LoadResult<Ready>)>,
    records: HashMap<Identity, Record>,
    cancel: Arc<AtomicBool>,
    settings: Arc<RwLock<Option<Arc<Settings>>>>,
    force_update_skull: Arc<AtomicBool>,
    epoch: u64,
    applied_generation: u64,
    next_ticket: u64,
}

struct Settings {
    generation: u64,
    config: Config,
    policy: Policy,
    sources: HashSet<[u8; 32]>,
    descriptor_sources: HashMap<[u8; 32], [u8; 32]>,
    descriptor_scope: String,
    java: Arc<java_worker::Registry>,
    game_profile: bool,
}

impl Settings {
    #[cfg(test)]
    fn new(generation: u64, config: &Config) -> Self {
        Self::with_registry(generation, config, &Default::default(), None)
    }

    fn with_registry(
        generation: u64, config: &Config, registry: &crate::profile::extensions::Registry,
        previous: Option<&Self>,
    ) -> Self {
        use crate::profile::extensions::DescriptorState;
        let enabled = || config.loadlist.iter().filter(|source| source.enabled());
        let policy = Policy::for_config(config);
        let mut descriptor_sources = HashMap::new();
        let sources = enabled().filter(|source| {
            ["root", "apiRoot", "sessionRoot"].into_iter()
                .filter_map(|key| source.text(key))
                .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
                .all(|url| policy.validate(url, crate::security::Purpose::Provider).is_ok())
        }).filter_map(|source| {
            if crate::config::java_provider_id(&source.api).is_some() {
                return None;
            }
            let state = registry.state(source);
            let id = source.fingerprint();
            let active = registry.fingerprint(source).or_else(|| {
                if matches!(state, Some(DescriptorState::Invalid | DescriptorState::Unavailable)) {
                    previous?.descriptor_sources.get(&id).copied()
                } else {
                    None
                }
            })?;
            if state.is_some() {
                descriptor_sources.insert(id, active);
            }
            Some(active)
        }).collect();
        Self {
            generation,
            config: config.clone(),
            policy,
            sources,
            descriptor_sources,
            descriptor_scope: registry.scope(),
            java: Default::default(),
            game_profile: enabled().any(|source| source.api.eq_ignore_ascii_case("GameProfile")),
        }
    }

    fn with_java(mut self, java: Arc<java_worker::Registry>) -> Self {
        self.sources.extend(self.config.loadlist.iter().filter(|source| source.enabled())
            .filter_map(|source| java.fingerprint(source)));
        self.java = java;
        self
    }

    fn revalidate(&self, ready: &mut Ready) -> [bool; 3] {
        ready.revalidate(&self.sources, self.game_profile, self.config.enable_cape, &self.policy)
    }
}

struct Job {
    identity: Identity,
    generation: u64,
    ticket: u64,
    cancelled: Arc<AtomicBool>,
}

impl Job {
    fn run<T>(&self, action: impl FnOnce() -> T) -> Option<T> {
        if self.cancelled.load(Ordering::Acquire) {
            return None;
        }
        let result = action();
        (!self.cancelled.load(Ordering::Acquire)).then_some(result)
    }
}

impl Runtime {
    fn start(root: PathBuf) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::sync_channel::<Job>(64);
        let (send, answers) = mpsc::sync_channel(64);
        let cancel = Arc::new(AtomicBool::new(false));
        let settings = Arc::new(RwLock::new(None));
        let worker_settings = settings.clone();
        let force_update_skull = Arc::new(AtomicBool::new(false));
        let worker_update_skull = force_update_skull.clone();
        let worker_root = root.clone();
        let stop = cancel.clone();
        // 配置生成、PNG 解码均在工作线程；游戏调用只提交不可变身份数据。
        let loader = std::thread::Builder::new()
            .name("Horizon CSL loader".into())
            .spawn(move || {
                let mut store = match ConfigStore::open(&worker_root) {
                    Ok(s) => s,
                    Err(e) => {
                        log::error!("Horizon CSL 配置加载失败：{e}");
                        return;
                    }
                };
                if let Ok(messages) = store.import_directory() {
                    for message in messages {
                        log::warn!("{message}");
                    }
                }
                let resolver = match Resolver::new(worker_root.clone(), stop.clone()) {
                    Ok(r) => r,
                    Err(e) => {
                        log::error!("Horizon CSL Profile 初始化失败：{e}");
                        return;
                    }
                };
                crate::LOG_STDOUT.store(store.current().enable_log_std_out, Ordering::Relaxed);
                worker_update_skull.store(store.current().force_update_skull, Ordering::Release);
                resolver.clean_on_start(store.current());
                crate::profile::java_worker::recover_scratch(&worker_root);
                let registry = crate::profile::extensions::Registry::load(&worker_root, store.current());
                let mut startup_config = store.current().clone();
                let (mut release, initial_java) = java_worker::Release::prepare(
                    &worker_root, &mut startup_config, store.generated(), &stop,
                );
                if startup_config.loadlist.len() != store.current().loadlist.len()
                    && let Err(error) = store.save_startup_defaults(startup_config.loadlist)
                {
                    log::warn!("Horizon CSL 无法保存首次 Java 插件默认条目：{error}");
                }
                let mut java = Arc::new(initial_java);
                let mut appearance = crate::mod_settings::Appearance::current();
                let mut initial_config = release.effective_config(store.current(), &java);
                appearance.apply_to(&mut initial_config);
                announce(store.current(), &release);
                if let Ok(mut active) = worker_settings.write() {
                    *active = Some(Arc::new(Settings::with_registry(0, &initial_config, &registry, None)
                        .with_java(java.clone())));
                }
                let receiver = Arc::new(Mutex::new(rx));
                let pool_size = store.current().thread_pool_size;
                let mut workers = Vec::with_capacity(pool_size);
                for number in 0..pool_size {
                    let rx = receiver.clone();
                    let send = send.clone();
                    let stop = stop.clone();
                    let settings = worker_settings.clone();
                    let mut resolver = resolver.fork();
                    match std::thread::Builder::new()
                        .name(format!("Horizon CSL worker {number}"))
                        .spawn(move || {
                            while !stop.load(Ordering::Acquire) {
                                let next = match rx.lock() {
                                    Ok(rx) => rx.recv_timeout(Duration::from_millis(100)),
                                    Err(_) => break,
                                };
                                let job = match next {
                                    Ok(i) => i,
                                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                                    Err(_) => break,
                                };
                                let Some(snapshot) = settings.read().ok().and_then(|active| active.clone()) else {
                                    break;
                                };
                                if snapshot.generation != job.generation {
                                    continue;
                                }
                                // Shared HTTP/decode flights may have other consumers.
                                // Skip a retired queued job or drop its completed result.
                                resolver.use_java_registry(snapshot.java.clone(), job.cancelled.clone());
                                let Some(answer) =
                                    job.run(|| load(&mut resolver, &snapshot.config, &job.identity))
                                else {
                                    continue;
                                };
                                if settings.read().ok().and_then(|active| active.clone())
                                    .is_none_or(|current| current.generation != snapshot.generation)
                                {
                                    continue;
                                }
                                if stop.load(Ordering::Acquire)
                                    || send
                                        .send((
                                            job.identity,
                                            snapshot.generation,
                                            job.ticket,
                                            snapshot.config.cache_expiry,
                                            answer,
                                        ))
                                        .is_err()
                                {
                                    break;
                                }
                            }
                        })
                    {
                        Ok(worker) => workers.push(worker),
                        Err(e) => log::error!("Horizon CSL 工作线程启动失败：{e}"),
                    }
                }
                if workers.is_empty() {
                    java.retire_missing(&Default::default());
                    return;
                }
                let mut checked = Instant::now();
                let mut modified = std::fs::metadata(worker_root.join("CustomSkinLoader.json"))
                    .and_then(|m| m.modified())
                    .ok();
                while !stop.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(100));
                    if checked.elapsed() >= Duration::from_secs(1) {
                        checked = Instant::now();
                        if workers.iter().all(std::thread::JoinHandle::is_finished) {
                            log::error!("Horizon CSL 所有工作线程已退出，准备重新初始化");
                            break;
                        }
                        let next = std::fs::metadata(worker_root.join("CustomSkinLoader.json"))
                            .and_then(|m| m.modified())
                            .ok();
                        let mut changed = false;
                        if next != modified {
                            modified = next;
                            if let Err(e) = store.reload() {
                                log::error!("Horizon CSL 重载失败，继续使用有效配置：{e}");
                            } else {
                                crate::LOG_STDOUT.store(store.current().enable_log_std_out, Ordering::Relaxed);
                                if store.current().thread_pool_size != pool_size {
                                    log::warn!("threadPoolSize 的变更将在客户端下次启动时生效");
                                }
                                changed = true;
                            }
                        }
                        let registry = crate::profile::extensions::Registry::load(&worker_root, store.current());
                        let scope = registry.scope();
                        let next_java = release.observe(&worker_root, store.current(), &java);
                        let next_appearance = crate::mod_settings::Appearance::current();
                        let appearance_changed = next_appearance != appearance;
                        appearance = next_appearance;
                        let mut effective = release.effective_config(store.current(), &next_java);
                        appearance.apply_to(&mut effective);
                        if changed {
                            announce(store.current(), &release);
                        }
                        if java.scope() != next_java.scope() || worker_settings.read().ok()
                            .and_then(|current| current.clone())
                            .is_some_and(|current| current.descriptor_scope != scope
                                || ((changed || appearance_changed) && serde_json::to_value(&current.config).ok()
                                    != serde_json::to_value(effective.as_ref()).ok()))
                        {
                            let _frame = policy_frame();
                            if let Ok(mut active) = worker_settings.write() {
                                worker_update_skull.store(
                                    store.current().force_update_skull,
                                    Ordering::Release,
                                );
                                let generation = active.as_ref().map_or(0, |s| s.generation.wrapping_add(1));
                                java.retire_missing(&next_java);
                                java = Arc::new(next_java);
                                *active = Some(Arc::new(Settings::with_registry(
                                    generation, &effective, &registry, active.as_deref(),
                                ).with_java(java.clone())));
                            }
                        }
                        if appearance_changed {
                            super::diagnostics::event(|| serde_json::json!({
                                "event": "csl_appearance_settings_changed",
                                "cape": effective.enable_cape,
                                "transparent_skin": effective.enable_transparent_skin,
                            }));
                        }
                        if changed {
                            super::diagnostics::event(|| serde_json::json!({"event":"csl_config_reloaded"}));
                        }
                    }
                }
                java.retire_missing(&Default::default());
            })?;
        Ok(Self {
            loader,
            retry_after: None,
            roster: RosterWindow::default(),
            root,
            jobs: tx,
            answers,
            records: HashMap::new(),
            cancel,
            settings,
            force_update_skull,
            epoch: super::server_profiles::epoch(),
            applied_generation: 0,
            next_ticket: 0,
        })
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

pub fn poll(root: PathBuf, players: Vec<Identity>) -> Vec<Ready> {
    poll_inner(root, players, false)
}

fn poll_inner(root: PathBuf, mut players: Vec<Identity>, full_roster: bool) -> Vec<Ready> {
    let Ok(mut guard) = ACTIVE.get_or_init(|| Mutex::new(None)).try_lock() else {
        return Vec::new();
    };
    // 只在旧加载线程已结束时重建，游戏线程不 join，不做文件 I/O。
    let now = Instant::now();
    if let Some(runtime) = guard.as_mut()
        && runtime.root == root
        && runtime.loader.is_finished()
    {
        if now < *runtime.retry_after.get_or_insert(now + RETRY_DELAY) {
            return Vec::new();
        }
        *guard = None;
    }
    if guard.as_ref().is_none_or(|r| r.root != root) {
        static SPAWN_FAILURE: Mutex<Option<(PathBuf, Instant)>> = Mutex::new(None);
        let mut retry = SPAWN_FAILURE.lock().unwrap_or_else(|e| e.into_inner());
        if retry.as_ref().is_some_and(|(path, until)| path == &root && now < *until) {
            return Vec::new();
        }
        *retry = None;
        *guard = match Runtime::start(root.clone()) {
            Ok(r) => Some(r),
            Err(e) => {
                *retry = Some((root, now + RETRY_DELAY));
                log::error!("Horizon CSL 工作线程启动失败：{e}");
                None
            }
        };
    }
    let Some(runtime) = guard.as_mut() else {
        return Vec::new();
    };
    let Some(settings) = runtime.settings.read().ok().and_then(|active| active.clone()) else {
        return Vec::new();
    };
    let generation = settings.generation;
    let force_update_skull = runtime.force_update_skull.load(Ordering::Acquire);
    let epoch = super::server_profiles::epoch();
    if runtime.epoch != epoch {
        runtime.records.clear();
        runtime.roster = RosterWindow::default();
        runtime.epoch = epoch;
    }
    if full_roster {
        players.retain(|identity| identity.player && identity.epoch == epoch);
        runtime.roster.select(&mut players, now);
        retain_current_players(&mut runtime.records, &players);
    }
    if runtime.applied_generation != generation {
        for (identity, record) in &mut runtime.records {
            record.refresh_settings(identity, &settings, now);
        }
        runtime.applied_generation = generation;
    }
    while let Ok((id, answer_generation, ticket, ttl, ready)) = runtime.answers.try_recv() {
        if answer_generation == generation {
            if let Some(record) = runtime.records.get_mut(&id) {
                if !record.accepts(&id, generation, ticket, epoch) {
                    continue;
                }
                if id.uuid_only_head() {
                    record.uuid_retry_after = uuid_retry_after(&ready, ttl);
                }
                match ready {
                    LoadResult::Textures(mut next) => {
                        settings.revalidate(&mut next);
                        if next.signed_skin && !record.ready.as_ref().is_some_and(|r| r.signed_skin)
                        {
                            log::info!(
                                "Horizon CSL 已应用经签名验证的皮肤：{:032x} ({})",
                                id.uuid,
                                if id.uuid_only_head() {
                                    "UUID-only"
                                } else if id.player {
                                    "roster"
                                } else {
                                    "head"
                                }
                            );
                        }
                        let failure = next
                            .failures
                            .iter()
                            .flatten()
                            .map(|f| format!("{f:?}"))
                            .collect::<Vec<_>>()
                            .join("; ");
                        if !failure.is_empty() && record.failure.as_deref() != Some(&failure) {
                            log::warn!("{} 的部分纹理失败，保留对应槽位：{failure}", id.name);
                        }
                        record.failure = if failure.is_empty() {
                            None
                        } else {
                            Some(failure)
                        };
                        if let Some(old) = record.ready.as_mut() {
                            old.merge(next);
                        } else {
                            record.ready = Some(next);
                        }
                    }
                    LoadResult::NoTextures => {
                        record.failure = None;
                        record.ready = Some(Ready::empty(id.uuid, ttl));
                    }
                    LoadResult::NetworkFailure(error) => {
                        if record.failure.as_deref() != Some(&error) {
                            log::debug!("{} 网络失败，保留当前有效纹理：{error}", id.name);
                        }
                        record.failure = Some(error);
                    }
                    LoadResult::ProfileFailure(error) => {
                        if record.failure.as_deref() != Some(&error) {
                            log::warn!("{} Profile 失败，保留当前有效纹理：{error}", id.name);
                        }
                        record.failure = Some(error);
                    }
                }
                record.pending = false;
                record.task = None;
                record.last = Instant::now();
            }
        }
    }
    runtime.records.retain(|id, v| {
        let limit = if id.uuid_only_head() {
            Duration::from_secs(120).max(v.uuid_retry_after)
        } else {
            Duration::from_secs(120)
        };
        v.pending || now.duration_since(v.last.max(v.seen)) < limit
    });
    let mut ready = Vec::new();
    let mut non_players = if full_roster {
        0
    } else {
        runtime.records.keys().filter(|id| !id.player).count()
    };
    for identity in players.into_iter().take(MAX_PLAYERS) {
        if identity.epoch != epoch {
            continue;
        }
        if !full_roster && identity.player {
            runtime.records.retain(|id, _| !id.player || id.uuid != identity.uuid || id == &identity);
        }
        if !runtime.records.contains_key(&identity) {
            if identity.player {
                if !full_roster && runtime.records.len() - non_players >= MAX_PLAYERS {
                    continue;
                }
            } else {
                if non_players >= MAX_HEADS {
                    // 新画面无需等待普通缓存过期。保留本帧近期绘制及正在解析的头颅。
                    let victim = runtime.records.iter()
                        .filter(|(id, record)| !id.player && !record.pending
                            && now.duration_since(record.seen) >= Duration::from_secs(1))
                        .min_by_key(|(_, record)| record.seen)
                        .map(|(id, _)| id.clone());
                    let Some(victim) = victim else { continue };
                    runtime.records.remove(&victim);
                } else {
                    non_players += 1;
                }
            }
        }
        let record = runtime.records.entry(identity.clone()).or_insert_with(|| Record {
            ready: initial_player(&identity),
            pending: false,
            last: now - Duration::from_secs(60),
            generation,
            ticket: 0,
            failure: None,
            seen: now,
            uuid_retry_after: Duration::ZERO,
            task: None,
        });
        record.seen = now;
        let ttl = record.ready.as_ref().map_or(2, |r| r.ttl.max(1));
        runtime.next_ticket = runtime.next_ticket.wrapping_add(1);
        if !record.keep_head_until_evicted(identity.head, force_update_skull)
            && record.due(now, ttl, identity.uuid_only_head())
        {
            let cancelled = Arc::new(AtomicBool::new(false));
            let job = Job {
                identity,
                generation,
                ticket: runtime.next_ticket,
                cancelled: cancelled.clone(),
            };
            if runtime.jobs.try_send(job).is_ok() {
                record.pending = true;
                record.ticket = runtime.next_ticket;
                record.task = Some(cancelled);
            }
        }
        if let Some(value) = &record.ready {
            ready.push(value.clone());
        }
    }
    ready
}
/// Returns sanitized Java Provider status for the active instance.
pub fn java_provider_status() -> serde_json::Value {
    ACTIVE.get().and_then(|active| active.lock().ok())
        .and_then(|runtime| runtime.as_ref()?.settings.read().ok()?.clone())
        .map_or_else(|| serde_json::json!([]), |settings| settings.java.diagnostics())
}

pub fn stop() {
    super::server_profiles::clear();
    if let Some(lock) = ACTIVE.get() {
        if let Ok(mut active) = lock.lock() {
            *active = None;
        }
    }
    super::hd_atlas::clear_session();
    super::pack_wings::clear_session();
}
pub fn forget_player(uuid: u128) {
    if let Some(active) = ACTIVE.get() {
        if let Ok(mut active) = active.try_lock() {
            if let Some(r) = active.as_mut() {
                r.records.retain(|id, _| !id.player || id.uuid != uuid);
            }
        }
    }
}

fn retain_current_players(records: &mut HashMap<Identity, Record>, players: &[Identity]) {
    let current: std::collections::HashSet<_> = players.iter().collect();
    // Drop departed and superseded records before polling worker completions.
    records.retain(|id, _| !id.player || current.contains(id));
}

pub fn poll_players(root: PathBuf, players: Vec<Identity>) -> Vec<Ready> {
    poll_inner(root, players, true)
}

pub fn active_animations() -> std::collections::HashSet<String> {
    let epoch = super::server_profiles::epoch();
    let Some(runtime) = ACTIVE.get().and_then(|active| active.try_lock().ok()) else {
        return Default::default();
    };
    runtime.as_ref().map_or_else(Default::default, |runtime| {
        let current = runtime.settings.read().ok().and_then(|active| active.clone());
        if current.is_some_and(|settings| settings.generation == runtime.applied_generation) {
            animation_locations(&runtime.records, epoch)
        } else {
            Default::default()
        }
    })
}

pub fn texture_is_current(location: &str) -> bool {
    let epoch = super::server_profiles::epoch();
    let Some(runtime) = ACTIVE.get().and_then(|active| active.try_lock().ok()) else {
        return false;
    };
    runtime.as_ref().is_some_and(|runtime| {
        let current = runtime.settings.read().ok().and_then(|active| active.clone());
        current.is_some_and(|settings| settings.generation == runtime.applied_generation)
            && current_texture_locations(&runtime.records, epoch, location)
    })
}

fn current_texture_locations(records: &HashMap<Identity, Record>, epoch: u64, location: &str) -> bool {
    records.iter()
        .filter(|(identity, _)| identity.epoch == epoch)
        .filter_map(|(_, record)| record.ready.as_ref())
        .flat_map(|ready| [ready.skin.as_ref(), ready.cape.as_ref(), ready.elytra.as_ref()])
        .flatten()
        .any(|texture| texture.location == location)
}

fn animation_locations(records: &HashMap<Identity, Record>, epoch: u64) -> std::collections::HashSet<String> {
    records.iter()
        .filter(|(identity, _)| identity.player && identity.epoch == epoch)
        .filter_map(|(_, record)| record.ready.as_ref())
        .flat_map(|ready| [ready.cape.as_ref(), ready.elytra.as_ref()])
        .flatten()
        .filter(|texture| texture.animation.is_some())
        .map(|texture| texture.location.clone())
        .collect()
}
pub fn cached(uuid: u128) -> Option<Ready> {
    let snapshot = super::server_profiles::snapshot(uuid);
    let active = ACTIVE.get()?.try_lock().ok()?;
    let runtime = active.as_ref()?;
    let generation = runtime.settings.read().ok()?.as_ref()?.generation;
    runtime
        .records
        .iter()
        .find(|(id, r)| {
            id.uuid == uuid
                && id.player
                && id.epoch == super::server_profiles::epoch()
                && snapshot
                    .as_ref()
                    .map_or(id.revision == 0, |p| p.revision == id.revision)
                && r.generation == generation
        })
        .and_then(|(_, r)| r.ready.clone())
}
pub fn known_name(uuid: u128) -> Option<String> {
    let active = ACTIVE.get()?.try_lock().ok()?;
    active
        .as_ref()?
        .records
        .keys()
        .find(|id| id.uuid == uuid)
        .map(|id| id.name.clone())
}

pub fn roster_head_skin(uuid: Option<u128>, name: Option<&str>) -> Option<Texture> {
    let active = ACTIVE.get()?.try_lock().ok()?;
    let runtime = active.as_ref()?;
    if runtime.force_update_skull.load(Ordering::Acquire) {
        return None;
    }
    let epoch = super::server_profiles::epoch();
    let generation = runtime.settings.read().ok()?.as_ref()?.generation;
    let mut matches = runtime.records.iter().filter(|(id, r)| {
        id.player
            && id.epoch == epoch
            && r.generation == generation
            && uuid.is_none_or(|uuid| uuid == id.uuid)
            && name.is_none_or(|name| id.name.eq_ignore_ascii_case(name))
    });
    let (id, record) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let revision = super::server_profiles::snapshot(id.uuid).map_or(0, |p| p.revision);
    if revision != id.revision {
        return None;
    }
    record.ready.as_ref()?.skin.as_ref().cloned()
}
fn announce(config: &Config, release: &java_worker::Release) {
    for key in config.unknown.keys() {
        log::warn!("Horizon CSL 保留未识别的配置字段，尚不执行：{key}");
    }
    for source in &config.loadlist {
        if let Err(e) = source.validate()
            && !release.recognizes_discovered_source(source)
        {
            log::warn!("{e}");
        }
    }
    let policy = crate::security::Policy::for_config(config);
    for source in config.loadlist.iter().filter(|source| source.enabled()) {
        if let Some(url) = ["root", "cape", "skin", "elytra"]
            .into_iter()
            .filter_map(|field| source.text(field))
            .find(|url| {
                url.starts_with("http://")
                    && policy
                        .validate(url, crate::security::Purpose::Provider)
                        .is_err()
            })
        {
            if let Ok(url) = url::Url::parse(url) {
                log::warn!(
                    "Horizon CSL 来源 {} 的 HTTP 主机 {} 尚未获信任",
                    source.name,
                    url.host_str().unwrap_or("?")
                );
            }
        }
    }
}

fn load(resolver: &mut Resolver, config: &Config, id: &Identity) -> LoadResult<Ready> {
    match load_inner(resolver, config, id) {
        Ok(result) => result,
        Err(e @ Error::Network(_)) | Err(e @ Error::Io(_)) | Err(e @ Error::Cancelled) => {
            LoadResult::NetworkFailure(e.to_string())
        }
        Err(e) => LoadResult::ProfileFailure(e.to_string()),
    }
}
fn load_inner(
    resolver: &mut Resolver,
    config: &Config,
    id: &Identity,
) -> Result<LoadResult<Ready>> {
    if !id.head && id.name.is_empty() {
        return Err(Error::Invalid("玩家名称无效".into()));
    }
    let mut server = Ok(crate::profile::resolver::CheckedGameProfile {
        profile: if id.player { Default::default() } else { id.server.clone() },
        ..Default::default()
    });
    let game_profile_enabled = config
        .loadlist
        .iter()
        .any(|s| s.enabled() && s.api.eq_ignore_ascii_case("GameProfile"));
    let public = if id.uuid_only_head() {
        let Some(public) = resolver.lookup_public_head(config, id.uuid)? else {
            return Ok(LoadResult::NoTextures);
        };
        Some(public)
    } else {
        None
    };
    let name = public
        .as_ref()
        .map_or(id.name.as_str(), |p| p.name.as_str());
    let mut signed = false;
    if game_profile_enabled {
        if let Some(p) = public.as_ref().and_then(|p| p.textures.as_ref()) {
            server = if p.signature.is_some() {
                resolver.checked_server_property(config, Some(id.uuid), p)
            } else {
                Err(Error::Security("Mojang UUID 响应缺少纹理签名".into()))
            };
            signed = p.signature.is_some() && server.is_ok();
        }
        if let Some(value) = &id.texture_property {
            let property = super::server_profiles::Property {
                name: "textures".into(),
                value: value.clone(),
                signature: id.texture_signature.clone(),
            };
            let expected = (!id.head || id.uuid != 0).then_some(id.uuid);
            server = resolver.checked_server_property(config, expected, &property);
            signed = property.signature.is_some() && server.is_ok();
            if id.player {
                super::diagnostics::checked_profile(id, &property, &server);
            }
        }
    }
    let identity_rejected = matches!(server, Err(Error::Security(_)));
    let (resolved, render) = match resolver.resolve_checked_for_render(
        config,
        name,
        id.uuid,
        server.as_ref(),
        id.server_address.as_deref(),
        id.head,
    ) {
        LoadResult::Textures(r) => r,
        LoadResult::NoTextures => return Ok(LoadResult::NoTextures),
        LoadResult::NetworkFailure(e) => return Ok(LoadResult::NetworkFailure(e)),
        LoadResult::ProfileFailure(_) if identity_rejected => {
            let mut ready = Ready::empty(id.uuid, config.cache_expiry);
            ready.skin = Change::Keep;
            ready.cape = Change::Keep;
            ready.elytra = Change::Keep;
            ready.rejected_server = [true; 3];
            return Ok(LoadResult::Textures(ready));
        }
        LoadResult::ProfileFailure(e) => return Ok(LoadResult::ProfileFailure(e)),
    };
    let mut result = Ready::empty(id.uuid, config.cache_expiry);
    result.access = render.access;
    result.rejections = render.denied_access;
    result.rejected_server = render.rejected_server_slots.map(|slot| identity_rejected || slot.is_some());
    for (index, change) in [&mut result.skin, &mut result.cape, &mut result.elytra]
        .into_iter()
        .enumerate()
    {
        if render.unknown || render.failures[index].is_some() {
            *change = Change::Keep;
        }
        if result.rejected_server[index] || !result.rejections[index].is_empty() {
            // An explicit rejection retires only the previously accepted matching source.
            *change = Change::Keep;
        }
    }
    if !config.enable_cape {
        result.cape = Change::Clear;
    }
    result.failures = render.failures;
    for (index, slot) in render.slots.into_iter().enumerate() {
        if id.head && index != 0 {
            break;
        }
        let Some(((texture, auto), from_server)) = slot else {
            continue;
        };
        if id.player && signed && from_server {
            let slot = ["skin", "cape", "elytra"][index];
            super::diagnostics::event(|| {
                serde_json::json!({"event":"signed_texture_decoded",
                    "uuid":format!("{:032x}", id.uuid), "epoch":id.epoch,"revision":id.revision,
                    "slot":slot, "location":texture.location})
            });
        }
        match index {
            0 => {
                result.signed_skin = from_server && signed;
                result.slim = match resolved.profile.model {
                    Model::Slim => true,
                    Model::Classic => false,
                    Model::Auto => auto,
                };
                result.skin = Change::Set(texture);
            }
            1 => result.cape = Change::Set(texture),
            _ => result.elytra = Change::Set(texture),
        }
    }
    Ok(LoadResult::Textures(result))
}
