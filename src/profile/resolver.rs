// SPDX-License-Identifier: GPL-3.0-only
use super::{extensions, java_worker, providers::{Pool, Prefetch, can_prefetch}};
#[path = "java_cache.rs"]
mod java_cache;
use super::textures::{Origin, Pixels, Rejection, TextureAccess, Textures};
use crate::{
    config::{Config, Source, java_provider_id, provider_extension_id},
    error::{Error, Result},
    network::{Http, HttpProof},
    profile::{Model, Profile, Property},
    provider, texture,
};
use crate::{
    horizon::state::LoadResult,
    security::{Policy, Purpose, is_http},
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
};
#[derive(Clone)]
pub struct Resolved {
    pub profile: Profile,
    pub authoritative: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CheckedGameProfile {
    pub profile: Profile,
    pub rejected: [Option<&'static str>; 3],
}

#[derive(Default)]
pub(super) struct ProviderProfile {
    profile: Profile,
    proofs: [Vec<HttpProof>; 3],
    rejected: [bool; 3],
}

impl From<Profile> for ProviderProfile {
    fn from(profile: Profile) -> Self {
        Self { profile, ..Self::default() }
    }
}

impl ProviderProfile {
    fn record(&mut self, proof: HttpProof) {
        for slot in &mut self.proofs {
            slot.push(proof.clone());
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct DiskProfile {
    #[serde(flatten)]
    profile: Profile,
    #[serde(default)]
    checked_remote_urls: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origins: Option<[Origin; 3]>,
}

impl DiskProfile {
    fn revalidate_origins(
        &mut self, config: &Config, policy: &Policy, registry: &extensions::Registry, name: &str, id: u128,
    ) -> [Origin; 3] {
        let mut origins = self.origins.take().unwrap_or_default();
        for (index, (kind, slot)) in [
            ("skin", &mut self.profile.skin), ("cape", &mut self.profile.cape),
            ("elytra", &mut self.profile.elytra),
        ].into_iter().enumerate() {
            let Some(path) = slot.as_deref() else { continue };
            let origin = &mut origins[index];
            let enabled = || config.loadlist.iter().filter(|source| source.enabled());
            if origin.profile_allowed(policy)
                && origin.source.is_some_and(|id| enabled().any(|source| registry.fingerprint(source) == Some(id)))
            {
                continue;
            }
            // A historical record may identify a local file by an unambiguous
            // current template. Never promote a remote URL on this path.
            if origin.profile_proofs.is_none() && !is_http(path) {
                let mut matches = enabled().filter(|source| {
                    origin.source.is_none_or(|id| id == source.fingerprint())
                        && java_cache::matches_local_template(path, source, kind, name, id)
                });
                if let Some(source) = matches.next()
                    && matches.next().is_none()
                {
                    *origin = Origin {
                        source: Some(source.fingerprint()),
                        profile_proofs: Some(Vec::new()),
                        agent: source.text("userAgent").map(str::to_owned),
                        ..Origin::default()
                    };
                    continue;
                }
            }
            log::debug!("Horizon CSL 跳过缺少有效来源证明的旧 ProfileCache 槽位 {kind}");
            *slot = None;
        }
        origins
    }
}

#[derive(Default)]
pub(crate) struct RenderSelection {
    pub slots: [Option<(Pixels, bool)>; 3],
    pub failures: [Option<crate::horizon::state::TextureFailure>; 3],
    pub unknown: bool,
    origins: [Origin; 3],
    pub(crate) rejected_server_slots: [Option<&'static str>; 3],
    pub(crate) access: [Option<TextureAccess>; 3],
    pub(crate) denied_access: [Vec<Rejection>; 3],
}

impl RenderSelection {
    fn accept(
        &mut self,
        resolver: &Resolver,
        config: &Config,
        policy: &Policy,
        candidate: &mut Profile,
        accepted: &Profile,
        origins: &[Origin; 3],
        offline: bool,
        failure: &mut Option<Error>,
    ) -> Result<()> {
        for (slot, (url, previous)) in [
            (&mut candidate.skin, &accepted.skin),
            (&mut candidate.cape, &accepted.cape),
            (&mut candidate.elytra, &accepted.elytra),
        ]
        .into_iter()
        .enumerate()
        {
            let Some(path) = url.as_deref().filter(|_| previous.is_none()) else {
                continue;
            };
            let origin = &origins[slot];
            let identity = origin.identity(path);
            if offline && self.denied_access[slot].iter().any(|rejection| {
                origin.source.is_none() || identity.as_ref().is_ok_and(|identity| {
                    rejection.targets(origin.source, identity, origin.purpose())
                })
            }) {
                *url = None;
                continue;
            }
            let loaded = if identity.is_err() {
                Err(Error::Security("纹理 URL 无法规范化".into()))
            } else if origin.profile_allowed(policy) {
                resolver.textures.get(
                resolver,
                &resolver.http,
                policy,
                config,
                &resolver.cancel,
                path,
                slot,
                origin,
                offline,
                )
            } else {
                Err(Error::Security("Profile 请求来源已失去授权".into()))
            };
            match loaded {
                Ok((pixels, access)) => {
                    self.slots[slot] = Some((pixels, origin.server));
                    self.origins[slot] = origin.clone();
                    self.access[slot] = Some(access);
                    self.failures[slot] = None;
                }
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(Error::NotFound) if origin.legacy => {
                    // Legacy 使用模板探测存在性；无文件并不表示已有 Profile 下载失败。
                    *url = None;
                }
                Err(error) => {
                    use crate::horizon::state::TextureFailure;
                    let (error, kind) = match error {
                        Error::NotFound => {
                            let reason = String::from("Profile 指定的纹理资源已不可用");
                            (
                                Error::Network(reason.clone()),
                                TextureFailure::Network(reason),
                            )
                        }
                        e @ (Error::Network(_) | Error::Io(_)) => {
                            let kind = TextureFailure::Network(e.to_string());
                            (e, kind)
                        }
                        e @ Error::Security(_) => {
                            if let Some(source) = origin.source {
                                self.denied_access[slot].push(match identity {
                                    Ok(url) => Rejection::Texture { source, url, purpose: origin.purpose() },
                                    Err(_) => Rejection::Profile(source),
                                });
                            }
                            let kind = TextureFailure::Policy(e.to_string());
                            (e, kind)
                        }
                        e => {
                            let kind = TextureFailure::Profile(e.to_string());
                            (e, kind)
                        }
                    };
                    failure.get_or_insert(error);
                    self.failures[slot].get_or_insert(kind);
                    *url = None;
                }
            }
        }
        Ok(())
    }
}

// 这些协议在响应内直接指定纹理位置；本地 JSON 仍可引用本地资源。
fn returns_remote_urls(s: &Source) -> bool {
    if s.api.eq_ignore_ascii_case("MojangAPI") || provider_extension_id(&s.api).is_some()
        || java_provider_id(&s.api).is_some() {
        return true;
    }
    (s.api.eq_ignore_ascii_case("ElyByAPI") || s.api.eq_ignore_ascii_case("MinecraftCapesAPI"))
        && s.text("root")
            .is_some_and(|r| r.starts_with("https://") || r.starts_with("http://"))
}

fn filter_remote_slots(profile: &mut Profile, policy: &Policy, failure: &mut Option<Error>) {
    for slot in [&mut profile.skin, &mut profile.cape, &mut profile.elytra] {
        if let Some(url) = slot
            && let Err(error) = policy.validate(url, Purpose::Provider)
        {
            failure.get_or_insert(error);
            *slot = None;
        }
    }
}
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub(crate) struct PublicHeadProfile {
    pub name: String,
    pub textures: Option<Property>,
}

pub(crate) fn parse_public_head(bytes: &[u8], id: u128) -> Result<Option<PublicHeadProfile>> {
    if bytes.is_empty() {
        return Ok(None); // Sessionserver 的 204 无内容。
    }
    if bytes.len() > 1024 * 1024 {
        return Err(Error::Invalid("UUID Profile 超过 1 MiB".into()));
    }
    let value: Value = serde_json::from_slice(bytes)?;
    if value
        .get("id")
        .and_then(Value::as_str)
        .and_then(|s| provider::uuid(s).ok())
        != Some(id)
    {
        return Err(Error::Security("UUID 服务响应的 id 不匹配".into()));
    }
    let head = crate::horizon::head::HeadProfile::parse(&value)?;
    let name = head
        .name
        .ok_or_else(|| Error::Invalid("UUID 服务响应缺少玩家名称".into()))?;
    Ok(Some(PublicHeadProfile {
        name,
        textures: head.property,
    }))
}

pub struct Resolver {
    root: PathBuf,
    http: Http,
    cancel: Arc<AtomicBool>,
    client_id: String,
    profiles: HashMap<String, (Instant, DiskProfile)>,
    names: Arc<Mutex<HashMap<String, (Instant, u128, HttpProof)>>>,
    cape_requests: Arc<Mutex<HashMap<CapeRequest, Weak<CapeResponse>>>>,
    textures: Arc<Textures>,
    providers: Arc<OnceLock<std::result::Result<Pool, String>>>,
    java: Arc<java_worker::Registry>,
    java_task: Option<Arc<AtomicBool>>,
    java_release: Arc<Mutex<Option<(java_worker::Release, Arc<java_worker::Registry>)>>>,
    #[cfg(test)]
    java_migration_for_test: bool,
}

type CapeMetadata = (Arc<[u8]>, Option<HttpProof>);
type CapeResponse = OnceLock<Result<Option<CapeMetadata>>>;

#[derive(PartialEq, Eq, Hash)]
struct CapeRequest {
    url: String,
    trust: String,
    provider_hosts: Vec<String>,
    server_texture: bool,
    disable_cache: bool,
    agent: String,
}

#[cfg(test)]
mod cape_requests_tests {
    use super::*;

    #[test]
    fn zero_profile_ttl_writes_offline_copy_but_never_retains_memory_entry() {
        let dir = crate::test_suite::tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Alice.json"), br#"{"skin":"a"}"#).unwrap();
        let mut config=Config::parse(r#"{"enableLocalProfileCache":true,"cacheExpiry":0,"loadlist":[{"name":"Local","type":"CustomSkinAPI","root":"./"}]}"#).unwrap();
        let mut resolver =
            Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let server = Profile::default();
        resolver.resolve(&config, "Alice", 1, &server).unwrap();
        assert!(resolver.profiles.is_empty());
        assert_eq!(
            std::fs::read_dir(dir.path().join("ProfileCache"))
                .unwrap()
                .count(),
            1
        );
        config.cache_expiry = 60;
        resolver.resolve(&config, "Alice", 1, &server).unwrap();
        let deadline = resolver.profiles.values_mut().next().unwrap();
        deadline.0 = Instant::now();
        std::fs::write(dir.path().join("Alice.json"), br#"{"skin":"b"}"#).unwrap();
        assert_eq!(
            resolver
                .resolve(&config, "Alice", 1, &server)
                .unwrap()
                .skin
                .as_deref(),
            Some("./textures/b")
        );
    }
    #[test]
    fn overlapping_requests_share_only_matching_trust_scope() {
        let dir = crate::test_suite::tempfile::tempdir().unwrap();
        let resolver = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let fork = resolver.fork();
        let key = |server_texture| CapeRequest {
            url: "https://textures.minecraft.net/texture/fixture.png.mcmeta".into(),
            trust: "fixture".into(),
            provider_hosts: vec!["textures.minecraft.net".into()],
            server_texture,
            disable_cache: true,
            agent: String::new(),
        };
        let first = resolver.shared_cape_request(key(false)).unwrap();
        let second = fork.shared_cape_request(key(false)).unwrap();
        let server = fork.shared_cape_request(key(true)).unwrap();
        assert!(first.set(Ok(Some((Arc::from(&b"metadata"[..]), None)))).is_ok());
        assert!(Arc::ptr_eq(&first, &second));
        assert!(!Arc::ptr_eq(&first, &server));
        assert_eq!(second.get().unwrap().as_ref().unwrap().as_ref().map(|(bytes, _)| &**bytes),
                   Some(&b"metadata"[..]));
        drop(first);
        drop(second);
        assert!(
            resolver
                .shared_cape_request(key(false))
                .unwrap()
                .get()
                .is_none()
        );
    }
}
impl Resolver {
    #[cfg(test)]
    pub(crate) fn test_timeout(&mut self, duration: Duration) {
        self.http = self.http.clone().with_test_timeout(duration);
    }

    pub(crate) fn clean_on_start(&self, config: &Config) {
        self.http.clean_on_start(config);
    }

    pub(crate) fn lookup_public_head(
        &self,
        c: &Config,
        id: u128,
    ) -> Result<Option<PublicHeadProfile>> {
        let policy = Policy {
            provider_hosts: vec!["sessionserver.mojang.com".into()],
            ..Policy::default()
        };
        let url = format!(
            "https://sessionserver.mojang.com/session/minecraft/profile/{id:032x}?unsigned=false"
        );
        match self.http.with_policy(policy, Purpose::Provider).fetch(
            &url,
            None,
            None,
            600,
            c.force_disable_cache,
        ) {
            Ok(bytes) => parse_public_head(&bytes, id),
            Err(Error::NotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn fork(&self) -> Self {
        Self {
            root: self.root.clone(),
            http: self.http.clone(),
            cancel: self.cancel.clone(),
            client_id: self.client_id.clone(),
            profiles: HashMap::new(),
            names: self.names.clone(),
            cape_requests: self.cape_requests.clone(),
            textures: self.textures.clone(),
            providers: self.providers.clone(),
            java: self.java.clone(),
            java_task: self.java_task.clone(),
            java_release: self.java_release.clone(),
            #[cfg(test)]
            java_migration_for_test: self.java_migration_for_test,
        }
    }
    pub fn new(root: PathBuf, cancel: Arc<AtomicBool>) -> Result<Self> {
        std::fs::create_dir_all(&root)?;
        let path = root.join("CustomSkinAPIPlus-ClientID");
        let client_id = match std::fs::read_to_string(&path)
            .ok()
            .filter(|s| uuid::Uuid::parse_str(s.trim()).is_ok())
        {
            Some(id) => id.trim().to_owned(),
            None => {
                let id = uuid::Uuid::new_v4().to_string();
                std::fs::write(path, &id)?;
                id
            }
        };
        Ok(Self {
            http: Http::new(root.join("caches/horizon-csl"), cancel.clone())?,
            root,
            cancel,
            client_id,
            profiles: HashMap::new(),
            names: Arc::new(Mutex::new(HashMap::new())),
            cape_requests: Default::default(),
            textures: Default::default(),
            providers: Default::default(),
            java: Default::default(),
            java_task: None,
            java_release: Default::default(),
            #[cfg(test)]
            java_migration_for_test: false,
        })
    }

    pub(crate) fn use_java_registry(&mut self, java: Arc<java_worker::Registry>, task: Arc<AtomicBool>) {
        self.java = java;
        self.java_task = Some(task);
    }

    #[cfg(test)]
    pub(crate) fn enable_java_migration_for_test(&mut self) {
        self.java_migration_for_test = true;
    }

    fn java_registry<'a>(&mut self, config: &'a Config) -> (Arc<java_worker::Registry>, std::borrow::Cow<'a, Config>) {
        if self.java_task.is_some() {
            return (self.java.clone(), std::borrow::Cow::Borrowed(config));
        }
        #[cfg(test)]
        if self.java_migration_for_test {
            let mut next = java_worker::Registry::refresh(&self.root, config, &self.java);
            next.confirm_candidate_approvals(&self.java, config);
            next.confirm_candidate_liveness(&self.java);
            self.java.retire_missing(&next);
            self.java = Arc::new(next);
            return (self.java.clone(), std::borrow::Cow::Borrowed(config));
        }
        let mut state = self.java_release.lock().unwrap_or_else(|error| error.into_inner());
        let (release, current) = if let Some((release, current)) = state.as_mut() {
            let next = release.observe(&self.root, config, current);
            current.retire_missing(&next);
            *current = Arc::new(next);
            (release, current)
        } else {
            let (release, registry) = java_worker::Release::prepare(
                &self.root, &mut config.clone(), false, &self.cancel,
            );
            let (release, registry) = state.insert((release, Arc::new(registry)));
            (release, registry)
        };
        self.java = current.clone();
        (self.java.clone(), release.effective_config(config, current))
    }

    /// Returns sanitized Java Provider status for this resolver.
    pub fn java_provider_status(&self) -> serde_json::Value {
        if self.java_task.is_none() {
            let shared = self.java_release.lock().unwrap_or_else(|error| error.into_inner());
            if let Some((_, registry)) = shared.as_ref() {
                return registry.diagnostics();
            }
        }
        self.java.diagnostics()
    }

    /// Reads a bounded resource from an enabled, locally approved Java Provider.
    /// Like Profile resolution, this operation belongs on a background thread.
    pub fn java_provider_resource(&mut self, config: &Config, source: &Source, path: &str) -> Result<Vec<u8>> {
        let (registry, effective) = self.java_registry(config);
        let source = if matches!(&effective, std::borrow::Cow::Owned(_))
            && source.enabled()
            && config.loadlist.iter().any(|requested| requested.fingerprint() == source.fingerprint())
        {
            effective.loadlist.iter()
                .find(|active| active.enabled() && active.api == source.api)
                .unwrap_or(source)
        } else {
            source
        };
        registry.resource(source, path, self.java_task.as_ref().unwrap_or(&self.cancel))
    }

    pub fn resolve(
        &mut self,
        config: &Config,
        name: &str,
        id: u128,
        server: &Profile,
    ) -> Result<Profile> {
        self.resolve_context(config, name, id, server, None)
    }
    pub fn resolve_context(
        &mut self,
        config: &Config,
        name: &str,
        id: u128,
        server: &Profile,
        address: Option<&str>,
    ) -> Result<Profile> {
        self.resolve_detailed(config, name, id, Ok(server), address)
            .map(|r| r.profile)
    }
    pub fn resolve_result(
        &mut self,
        config: &Config,
        name: &str,
        id: u128,
        server: &Profile,
        address: Option<&str>,
    ) -> LoadResult<Resolved> {
        self.resolve_server_result(config, name, id, Ok(server), address)
    }
    /// 验证失败只令 GameProfile 来源失败；绝不把未验证属性当作空资料。
    pub fn resolve_server_result(
        &mut self,
        config: &Config,
        name: &str,
        id: u128,
        server: std::result::Result<&Profile, &Error>,
        address: Option<&str>,
    ) -> LoadResult<Resolved> {
        Self::as_load_result(self.resolve_at_target(
            config,
            name,
            id,
            server,
            address,
            Instant::now(),
            false,
            None,
        ))
    }

    #[cfg(test)]
    pub(crate) fn resolve_for_render(
        &mut self,
        config: &Config,
        name: &str,
        id: u128,
        server: std::result::Result<&Profile, &Error>,
        address: Option<&str>,
        head: bool,
    ) -> LoadResult<(Resolved, RenderSelection)> {
        self.render_with_server(config, name, id, server, address, head, [None; 3])
    }

    pub(crate) fn resolve_checked_for_render(
        &mut self,
        config: &Config,
        name: &str,
        id: u128,
        server: std::result::Result<&CheckedGameProfile, &Error>,
        address: Option<&str>,
        head: bool,
    ) -> LoadResult<(Resolved, RenderSelection)> {
        let rejected = server.as_ref().map_or([None; 3], |checked| checked.rejected);
        self.render_with_server(config, name, id, server.map(|checked| &checked.profile), address, head, rejected)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_with_server(
        &mut self,
        config: &Config,
        name: &str,
        id: u128,
        server: std::result::Result<&Profile, &Error>,
        address: Option<&str>,
        head: bool,
        rejected: [Option<&'static str>; 3],
    ) -> LoadResult<(Resolved, RenderSelection)> {
        let source_rejected = server.is_ok_and(|profile| profile.empty())
            && rejected.iter().any(Option::is_some);
        let mut render = RenderSelection {
            rejected_server_slots: rejected,
            unknown: source_rejected,
            ..Default::default()
        };
        let result = self.resolve_at_target(
            config,
            name,
            id,
            server,
            address,
            Instant::now(),
            head,
            Some(&mut render),
        );
        if result.is_err()
            && (render.rejected_server_slots.iter().any(Option::is_some)
                || render.denied_access.iter().any(|slots| !slots.is_empty()))
            && !matches!(result, Err(Error::Cancelled))
        {
            return LoadResult::Textures((Resolved {
                profile: Profile::default(),
                authoritative: false,
            }, render));
        }
        Self::as_load_result(result.map(|r| (r, render)))
    }

    fn as_load_result<T>(result: Result<T>) -> LoadResult<T> {
        match result {
            Ok(r) => LoadResult::Textures(r),
            Err(Error::NotFound) => LoadResult::NoTextures,
            Err(e @ Error::Network(_)) | Err(e @ Error::Io(_)) | Err(e @ Error::Cancelled) => {
                LoadResult::NetworkFailure(e.to_string())
            }
            Err(e) => LoadResult::ProfileFailure(e.to_string()),
        }
    }
    fn resolve_detailed(
        &mut self,
        config: &Config,
        name: &str,
        id: u128,
        server: std::result::Result<&Profile, &Error>,
        address: Option<&str>,
    ) -> Result<Resolved> {
        self.resolve_at(config, name, id, server, address, Instant::now())
    }

    fn resolve_at(
        &mut self,
        config: &Config,
        name: &str,
        id: u128,
        server: std::result::Result<&Profile, &Error>,
        address: Option<&str>,
        now: Instant,
    ) -> Result<Resolved> {
        self.resolve_at_target(config, name, id, server, address, now, false, None)
    }

    fn resolve_at_target(
        &mut self,
        config: &Config,
        name: &str,
        id: u128,
        server: std::result::Result<&Profile, &Error>,
        address: Option<&str>,
        now: Instant,
        head: bool,
        mut render: Option<&mut RenderSelection>,
    ) -> Result<Resolved> {
        if self.cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        if name.len() > 64 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(Error::Invalid("玩家名称无效".into()));
        }
        // 错误状态不读写 Profile 缓存，避免验证失败复用旧服务器属性或缓存清理指令。
        let cacheable_server = server.is_ok();
        let rejected = render.as_ref().map_or([None; 3], |r| r.rejected_server_slots);
        let rejection_key = rejected.into_iter().enumerate().fold(0, |mask, (index, reason)| {
            mask | if reason.is_some() { 1 << index } else { 0 }
        });
        let server_key = match server {
            Ok(p) => serde_json::to_string(p)?,
            Err(e) => format!("rejected:{e}"),
        };
        // 只取首个来源时，头颅必须继续查到皮肤；该结果不能污染玩家的旧缓存键。
        let scope = if head && !config.force_load_all_textures {
            ":head"
        } else {
            ""
        };
        let (java, effective) = self.java_registry(config);
        let config = effective.as_ref();
        let plugins = extensions::Registry::load(&self.root, config);
        let plugin_scope = format!("{}{}", plugins.scope(), java.scope());
        let fingerprint = |source: &Source| {
            if java_provider_id(&source.api).is_some() {
                java.fingerprint(source)
            } else {
                plugins.fingerprint(source)
            }
        };
        // Partial validation has its own key: never load a pre-0.2.8 or all-valid snapshot
        // for a Property with a rejected slot, even when the surviving URLs are identical.
        let checked_scope = if rejection_key != 0 {
            format!(":gameprofile-slot-validation-v1:{rejection_key}")
        } else {
            String::new()
        };
        let prior_key = format!(
            "{:x}",
            Sha256::digest(format!(
                "{id:032x}:{name}:{}:{}:{address:?}{scope}{plugin_scope}{checked_scope}",
                serde_json::to_string(config)?,
                server_key
            ))
        );
        let key = if render.is_some() {
            format!("{:x}", Sha256::digest(format!("{prior_key}:render")))
        } else {
            prior_key.clone()
        };
        let policy = Policy::for_config(config);
        let cache_enabled = !config.force_disable_cache && cacheable_server;
        let disk_enabled = cache_enabled && config.enable_local_profile_cache;
        // 内存 TTL 用单调时钟；系统校时不能复活过期的玩家资料。
        if !config.force_disable_cache
            && cacheable_server
            && let Some((expires, cached)) = self.profiles.get(&key)
            && *expires > now
        {
            let mut profile = cached.profile.clone();
            let mut failure = None;
            if let (Some(render), Some(origins)) = (render.as_deref_mut(), &cached.origins) {
                if let Ok(server) = server {
                    constrain_cached_server_slots(&mut profile, origins, server);
                }
                render.accept(
                    self,
                    config,
                    &policy,
                    &mut profile,
                    &Profile::default(),
                    origins,
                    false,
                    &mut failure,
                )?;
                if failure.is_some() || profile != cached.profile {
                    *render = RenderSelection {
                        rejected_server_slots: rejected,
                        denied_access: std::mem::take(&mut render.denied_access),
                        unknown: server.is_ok_and(|profile| profile.empty())
                            && rejection_key != 0,
                        ..Default::default()
                    };
                }
            }
            if java.has_retired() {
                return Err(Error::Cancelled);
            }
            if failure.is_none() && profile == cached.profile {
                let mut restored = false;
                if disk_enabled && let Some(render) = render.as_deref_mut() {
                    restored = self.recover_java_slots(
                        config, &policy, name, id, head, &mut profile, render, &mut failure,
                    )?;
                }
                return Ok(Resolved {
                    profile,
                    authoritative: !restored,
                });
            }
            self.profiles.remove(&key);
        }
        let mut profile = Profile::default();
        let mut accepted_origins = std::array::from_fn(|_| Origin::default());
        let mut failure = None;
        let mut prefetch = Prefetch::default();
        let mut snapshot = None;
        let sources: Vec<_> = config.loadlist.iter().filter(|s| s.enabled()).collect();
        for (index, source) in sources.iter().copied().enumerate() {
            if self.cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            if name.is_empty() && !source.api.eq_ignore_ascii_case("GameProfile") {
                continue;
            }
            let empty = Profile::default();
            let next = if source.api.eq_ignore_ascii_case("GameProfile") {
                match server {
                    Ok(p) => self.source(source, config, name, p, address),
                    Err(e) => Err(match e {
                        Error::Network(_) | Error::Io(_) | Error::NotFound => {
                            Error::Network(e.to_string())
                        }
                        Error::Cancelled => Error::Cancelled,
                        _ => Error::Security(e.to_string()),
                    }),
                }
            } else if source.api.eq_ignore_ascii_case("legacy") {
                self.legacy_profile(source, config, name, &mut failure, render.is_none())
            } else if java_provider_id(&source.api).is_some() {
                java.profile(source, name, id, self.java_task.as_ref().unwrap_or(&self.cancel))
                    .map(ProviderProfile::from)
            } else if provider_extension_id(&source.api).is_some() {
                (|| {
                    source.validate().map_err(Error::Invalid)?;
                    let plugin = plugins.get(source)?;
                    let root = source.text("root").ok_or_else(|| Error::Invalid("缺少插件 API Root".into()))?;
                    let url = plugin.endpoint(root, name)?;
                    self.json_profile(&url, None, source, config, |json| plugin.parse(json))
                })()
            } else if render.is_some() && can_prefetch(source) {
                if prefetch.is_idle() {
                    let pool = self.providers.get_or_init(|| {
                        Pool::start(config.thread_pool_size).map_err(|e| e.to_string())
                    });
                    if let Ok(pool) = pool {
                        let snapshot = snapshot.get_or_insert_with(|| Arc::new(config.clone()));
                        let cancelled = prefetch.cancel.clone();
                        prefetch.fill(
                            pool,
                            &self.cancel,
                            sources[index..]
                                .iter()
                                .copied()
                                .take_while(|s| can_prefetch(s)),
                            |s, answer| {
                                let mut worker = self.fork();
                                worker.http = worker.http.with_task_cancel(cancelled.clone());
                                let cancelled = cancelled.clone();
                                let source = s.clone();
                                let config = snapshot.clone();
                                let name = name.to_owned();
                                let address = address.map(str::to_owned);
                                Box::new(move || {
                                    if !cancelled.load(Ordering::Acquire)
                                        && !worker.cancel.load(Ordering::Acquire)
                                    {
                                        let result = worker.source(
                                            &source,
                                            &config,
                                            &name,
                                            &Profile::default(),
                                            address.as_deref(),
                                        );
                                        let _ = answer.send(result);
                                    }
                                })
                            },
                        )?;
                    }
                }
                if prefetch.is_idle() {
                    self.source(source, config, name, &empty, address)
                } else {
                    prefetch.next(&self.cancel)
                }
            } else {
                self.source(source, config, name, &empty, address)
            };
            match next {
                Ok(ProviderProfile { profile: mut next, proofs, rejected }) => {
                    if render.is_none() && returns_remote_urls(source) {
                        filter_remote_slots(&mut next, &policy, &mut failure);
                    }
                    let Some(source_id) = fingerprint(source) else {
                        continue;
                    };
                    let origins = proofs.map(|profile_proofs| Origin {
                        server: source.api.eq_ignore_ascii_case("GameProfile"),
                        legacy: source.api.eq_ignore_ascii_case("Legacy"),
                        remote: returns_remote_urls(source),
                        agent: source.text("userAgent").map(str::to_owned),
                        source: Some(source_id),
                        profile_proofs: Some(profile_proofs),
                    });
                    if let Some(render) = render.as_deref_mut() {
                        for (index, rejected) in rejected.into_iter().enumerate() {
                            if rejected {
                                render.denied_access[index].push(Rejection::Profile(source_id));
                            }
                        }
                        render.accept(
                            self,
                            config,
                            &policy,
                            &mut next,
                            &profile,
                            &origins,
                            false,
                            &mut failure,
                        )?;
                    }
                    if next.empty() {
                        continue;
                    }
                    for (index, (previous, incoming)) in [
                        (&profile.skin, &next.skin), (&profile.cape, &next.cape), (&profile.elytra, &next.elytra),
                    ].into_iter().enumerate() {
                        if previous.is_none() && incoming.is_some() {
                            accepted_origins[index] = origins[index].clone();
                        }
                    }
                    profile.mix(next);
                    if head && profile.skin.is_none() {
                        continue;
                    }
                    if !config.force_load_all_textures || profile.full() {
                        break;
                    }
                }
                Err(Error::NotFound) => {}
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(e) => {
                    if matches!(e, Error::Security(_))
                        && !source.api.eq_ignore_ascii_case("GameProfile")
                        && let Some(source_id) = fingerprint(source)
                        && let Some(render) = render.as_deref_mut()
                    {
                        for rejected in &mut render.denied_access {
                            rejected.push(Rejection::Profile(source_id));
                        }
                    }
                    log::debug!("Horizon CSL 来源 {} 未返回可用资料：{e}", source.name);
                    // 保留优先级最高的失败；低优先级失败不能掩盖签名/信任拒绝。
                    if failure.is_none() {
                        failure = Some(e);
                    }
                    if let Some(render) = render.as_deref_mut() {
                        render.unknown = true;
                    }
                }
            }
        }
        drop(prefetch);
        if !config.enable_cape {
            profile.cape = None;
            if let Some(render) = render.as_deref_mut() {
                render.slots[1] = None;
                render.access[1] = None;
                render.failures[1] = None;
            }
        }
        let path = self
            .root
            .join("ProfileCache")
            .join(format!("horizon-{key}.json"));
        let prior_path = path.with_file_name(format!("horizon-{prior_key}.json"));
        let mut rust_fallback = false;
        if profile.empty() || (render.is_some() && !profile.full_with_elytra()) {
            if failure.is_some() && disk_enabled {
                for snapshot in
                    std::iter::once(&path).chain((path != prior_path).then_some(&prior_path))
                {
                    if let Ok(f) = std::fs::File::open(snapshot) {
                        if let Ok(mut stored) =
                            serde_json::from_reader::<_, DiskProfile>(f.take(1024 * 1024))
                        {
                            if !stored.checked_remote_urls {
                                log::debug!("Horizon CSL 使用逐槽来源规则复核旧 ProfileCache 格式");
                            }
                            if !config.enable_cape {
                                stored.profile.cape = None;
                            }
                            let origins = stored.revalidate_origins(
                                config, &policy, &plugins, name, id,
                            );
                            if let Ok(server) = server {
                                constrain_cached_server_slots(&mut stored.profile, &origins, server);
                            }
                            if let Some(render) = render.as_deref_mut() {
                                for (slot, previous) in [
                                    (&mut stored.profile.skin, &profile.skin),
                                    (&mut stored.profile.cape, &profile.cape),
                                    (&mut stored.profile.elytra, &profile.elytra),
                                ] {
                                    if previous.is_some() { *slot = None; }
                                }
                                render.accept(
                                    self, config, &policy, &mut stored.profile, &profile,
                                    &origins, true, &mut failure,
                                )?;
                                render.unknown = true;
                            }
                            if !stored.profile.empty() {
                                profile.mix(stored.profile);
                                rust_fallback = true;
                                break;
                            }
                        }
                    }
                }
            }
            if profile.empty() && failure.is_none() && cache_enabled {
                self.profiles.remove(&key);
                if disk_enabled {
                    for snapshot in
                        std::iter::once(&path).chain((path != prior_path).then_some(&prior_path))
                    {
                        if let Err(error) = std::fs::remove_file(snapshot)
                            && error.kind() != std::io::ErrorKind::NotFound
                        {
                            log::warn!("Horizon CSL 无法移除已确认失效的 Profile 缓存：{error}");
                        }
                    }
                }
            }
        }
        if java.has_retired() {
            return Err(Error::Cancelled);
        }
        // Keep verified live Rust state independently of Java compatibility output.
        if !profile.empty() && cache_enabled && failure.is_none() {
            let stored = DiskProfile {
                profile: profile.clone(),
                checked_remote_urls: true,
                origins: Some(render.as_ref().map_or(accepted_origins, |r| r.origins.clone())),
            };
            if config.cache_expiry > 0
                && let Some(deadline) = now.checked_add(Duration::from_secs(config.cache_expiry))
            {
                if self.profiles.len() >= 512 {
                    self.profiles.retain(|_, (expiry, _)| *expiry > now);
                    if self.profiles.len() >= 512 {
                        self.profiles.clear();
                    }
                }
                self.profiles.insert(key, (deadline, stored.clone()));
            }
            if disk_enabled {
                match crate::cache_file::write_json(&path, &stored) {
                    Ok(()) => {
                        self.clean_profiles();
                        if config.horizon_write_java_local_profile_cache && render.is_some()
                            && let Err(error) = java_cache::write_local(&self.root, config, name, id, &stored)
                        {
                            log::warn!("Horizon CSL Java ProfileCache 写入失败：{error}");
                        }
                    }
                    Err(error) => log::warn!("Horizon CSL Profile 缓存写入失败：{error}"),
                }
            }
        }
        let mut restored = false;
        if disk_enabled && let Some(render) = render.as_deref_mut() {
            restored = self.recover_java_slots(
                config, &policy, name, id, head, &mut profile, render, &mut failure,
            )?;
        }
        if profile.empty() {
            return Err(failure.unwrap_or(Error::NotFound));
        }
        Ok(Resolved {
            profile,
            authoritative: failure.is_none() && !rust_fallback && !restored,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn recover_java_slots(
        &self,
        config: &Config,
        policy: &Policy,
        name: &str,
        id: u128,
        head: bool,
        profile: &mut Profile,
        render: &mut RenderSelection,
        failure: &mut Option<Error>,
    ) -> Result<bool> {
        if (head && profile.skin.is_some())
            || (!config.force_load_all_textures && !profile.empty())
            || (profile.full() && profile.elytra.is_some())
        {
            return Ok(false);
        }
        let (mut candidate, origins) = match java_cache::load(&self.root, config, policy, name, id) {
            Ok(Some(DiskProfile { profile, origins: Some(origins), .. })) => (profile, origins),
            Ok(_) => return Ok(false),
            Err(error) => {
                log::debug!("Horizon CSL Java ProfileCache 未读取：{error}");
                return Ok(false);
            }
        };
        if profile.skin.is_some() { candidate.skin = None; }
        if head || profile.cape.is_some() { candidate.cape = None; }
        if head || profile.elytra.is_some() { candidate.elytra = None; }
        render.accept(self, config, policy, &mut candidate, profile, &origins, true, failure)?;
        let restored = !candidate.empty();
        if restored {
            profile.mix(candidate);
        }
        Ok(restored)
    }

    fn clean_profiles(&self) {
        let Ok(entries) = std::fs::read_dir(self.root.join("ProfileCache")) else {
            return;
        };
        let mut files: Vec<_> = entries
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|s| s.starts_with("horizon-") && s.ends_with(".json"))
            })
            .filter_map(|e| {
                e.metadata()
                    .ok()
                    .map(|m| (m.modified().ok(), m.len(), e.path()))
            })
            .collect();
        let mut bytes: u64 = files.iter().map(|f| f.1).sum();
        let mut count = files.len();
        files.sort_by_key(|f| f.0);
        for (_, size, path) in files {
            if count <= 512 && bytes <= 32 * 1024 * 1024 {
                break;
            }
            if std::fs::remove_file(path).is_ok() {
                bytes = bytes.saturating_sub(size);
                count = count.saturating_sub(1);
            }
        }
    }
    fn source(
        &self,
        s: &Source,
        c: &Config,
        name: &str,
        server: &Profile,
        address: Option<&str>,
    ) -> Result<ProviderProfile> {
        s.validate().map_err(Error::Invalid)?;
        let kind = s.api.to_ascii_lowercase();
        match kind.as_str() {
            "gameprofile" => Ok(server.clone().into()),
            "mojangapi" => {
                let api = s.text("apiRoot").unwrap_or("https://api.mojang.com/");
                let session = s
                    .text("sessionRoot")
                    .unwrap_or("https://sessionserver.mojang.com/");
                let (id, proof) = self.mojang_id(api, name, c, s.text("userAgent"))?;
                let mut result = self.json_profile(
                    &format!("{session}session/minecraft/profile/{id:032x}"),
                    None,
                    s,
                    c,
                    |json| {
                        let object = json
                            .as_object()
                            .ok_or_else(|| Error::Invalid("Mojang 会话 Profile 应为对象".into()))?;
                        if let Some(actual) = object.get("id") {
                            let actual = actual
                                .as_str()
                                .ok_or_else(|| Error::Invalid("Mojang 会话 id 类型无效".into()))?;
                            if provider::uuid(actual)? != id {
                                return Err(Error::Security(
                                    "Mojang 会话 Profile 的 id 与查询 UUID 不匹配".into(),
                                ));
                            }
                        }
                        provider::parse_game_profile_for(
                            object.get("properties").unwrap_or(&Value::Null),
                            Some(id),
                        )
                    },
                )?;
                result.record(proof);
                Ok(result)
            }
            _ => {
                let root = s
                    .text("root")
                    .ok_or_else(|| Error::Invalid("缺少 API Root".into()))?;
                let mut payload = None;
                let mut name_proof = None;
                let url = match kind.as_str() {
                    "customskinapi" | "uniskinapi" => format!("{root}{name}.json"),
                    "customskinapiplus" => {
                        let mut body = json!({"gameVersion":"26.3","modVersion":"15.1","clientID":self.client_id});
                        if s.options.get("shareServerAddress").is_none_or(|value| value.as_bool() == Some(true))
                            && let Some(address) = address.filter(|address| super::plus_address::public_connection_address(address))
                        {
                            body["serverAddress"] = json!(address);
                        }
                        payload = Some(body.to_string());
                        format!("{root}{name}.json")
                    }
                    "elybyapi" => format!("{root}{name}"),
                    "minecraftcapesapi" => {
                        let (id, proof) = self.mojang_id("https://api.mojang.com/", name, c, s.text("userAgent"))?;
                        name_proof = Some(proof);
                        format!("{root}{id:032x}")
                    }
                    "wynntilsapi"
                        if !root.starts_with("https://") && !root.starts_with("http://") =>
                    {
                        root.to_owned()
                    }
                    "wynntilsapi" => {
                        let (id, proof) = self.mojang_id("https://api.mojang.com/", name, c, s.text("userAgent"))?;
                        name_proof = Some(proof);
                        payload = Some(json!({"uuid": uuid::Uuid::from_u128(id).to_string()}).to_string());
                        root.to_owned()
                    }
                    _ => return Err(Error::Invalid("不支持的 API 类型".into())),
                };
                let mut result = self.json_profile(&url, payload.as_deref(), s, c, |json| match kind.as_str() {
                    "customskinapi" | "customskinapiplus" => provider::parse_custom(root, json),
                    "uniskinapi" => provider::parse_uni(root, json),
                    "elybyapi" => provider::parse_textures(json),
                    "minecraftcapesapi" => provider::parse_capes(json),
                    "wynntilsapi" => provider::parse_wynntils(json),
                    _ => Err(Error::Invalid("API 类型错误".into())),
                })?;
                if let Some(proof) = name_proof { result.record(proof); }
                Ok(result)
            }
        }
    }
    /// Serialize an explicit Java ProfileCache export without replacing an existing cache file.
    pub fn export_java_local_profile(
        &self,
        config: &Config,
        name: &str,
        id: u128,
        profile: &Profile,
    ) -> Result<Vec<u8>> {
        java_cache::export_local(&self.root, config, name, id, profile)
    }

    fn legacy_profile(
        &self,
        source: &Source,
        config: &Config,
        name: &str,
        failure: &mut Option<Error>,
        probe: bool,
    ) -> Result<ProviderProfile> {
        source.validate().map_err(Error::Invalid)?;
        let mut result = ProviderProfile::default();
        for (index, (key, slot)) in [
            ("skin", &mut result.profile.skin),
            ("cape", &mut result.profile.cape),
            ("elytra", &mut result.profile.elytra),
        ].into_iter().enumerate() {
            let Some(template) = source.text(key).filter(|s| !s.is_empty()) else {
                continue;
            };
            match self.legacy_texture(source, config, name, template, probe) {
                Ok((url, proof)) => {
                    *slot = Some(url);
                    result.proofs[index].extend(proof);
                }
                Err(Error::NotFound) => {}
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(error) => {
                    // 只有明确拒绝会失效旧槽，网络失败保留回退。
                    result.rejected[index] = matches!(error, Error::Security(_));
                    failure.get_or_insert(error);
                }
            }
        }
        let default_model = if source.options.get("horizonJavaLegacyModel") == Some(&Value::Bool(true)) {
            "default"
        } else {
            "auto"
        };
        result.profile.model = match source
            .text("model")
            .unwrap_or(default_model)
            .to_ascii_lowercase()
            .as_str()
        {
            "slim" | "alex" => Model::Slim,
            "classic" | "default" | "steve" => Model::Classic,
            _ => Model::Auto,
        };
        Ok(result)
    }

    fn legacy_texture(
        &self,
        source: &Source,
        config: &Config,
        name: &str,
        template: &str,
        probe: bool,
    ) -> Result<(String, Option<HttpProof>)> {
        let mut url = template.replace("{USERNAME}", name);
        let mut name_proof = None;
        let agent = source.text("userAgent");
        if url.contains("{UUID}") || url.contains("{STANDARD_UUID}") {
            let (id, proof) = self.mojang_id("https://api.mojang.com/", name, config, agent)?;
            name_proof = Some(proof);
            url = url
                .replace("{UUID}", &format!("{id:032x}"))
                .replace("{STANDARD_UUID}", &uuid::Uuid::from_u128(id).to_string());
        }
        if !probe {
            return Ok((url, name_proof));
        }
        if is_http(&url) {
            let check = source.options.get("checkPNG").and_then(Value::as_bool) == Some(true);
            self.http_bytes(&url, config, agent, Purpose::Provider, check)?;
        } else {
            self.bytes(&url, config, agent)?;
        }
        Ok((url, name_proof))
    }

    fn mojang_id(&self, root: &str, name: &str, c: &Config, agent: Option<&str>) -> Result<(u128, HttpProof)> {
        let now = Instant::now();
        let policy = Policy::for_config(c);
        let url = format!("{root}profiles/minecraft");
        let endpoint = policy.validate(&url, Purpose::Provider)?;
        let key = serde_json::to_string(&(
            endpoint.as_str(),
            name.to_ascii_lowercase(),
            crate::network::user_agent(agent),
            &policy.trusted_hosts,
            &policy.provider_hosts,
        ))?;
        if !c.force_disable_cache {
            if let Ok(names) = self.names.lock() {
                if let Some((expiry, id, proof)) = names.get(&key) {
                    if *expiry > now {
                        return Ok((*id, proof.clone()));
                    }
                }
            }
        }
        let payload = json!([name]).to_string();
        let (response, proof): (Value, _) = self.http
            .with_policy(policy, Purpose::Provider)
            .fetch_profile(endpoint.as_str(), Some(&payload), agent, c.force_disable_cache, |bytes| {
                Ok(serde_json::from_slice(bytes)?)
            })?;
        let entries = response
            .as_array()
            .ok_or_else(|| Error::Invalid("Mojang 名称查询应返回数组".into()))?;
        let entry = entries.first().ok_or(Error::NotFound)?;
        let id = entry
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Invalid("Mojang 未找到名称对应的 UUID".into()))?;
        let id = provider::uuid(id)?;
        if !c.force_disable_cache {
            if let Ok(mut names) = self.names.lock() {
                if names.len() >= 512 {
                    names.retain(|_, (expiry, _, _)| *expiry > now);
                    if names.len() >= 512 {
                        names.clear();
                    }
                }
                names.insert(key, (now + Duration::from_secs(600), id, proof.clone()));
            }
        }
        Ok((id, proof))
    }
    fn json_profile(
        &self,
        url: &str,
        payload: Option<&str>,
        source: &Source,
        c: &Config,
        parse: impl Fn(&Value) -> Result<Profile>,
    ) -> Result<ProviderProfile> {
        let validate = |bytes: &[u8]| parse(&serde_json::from_slice(bytes)?);
        if is_http(url) {
            let (profile, proof) = self.http
                .with_policy(Policy::for_config(c), Purpose::Provider)
                .fetch_profile(
                    url,
                    payload,
                    source.text("userAgent"),
                    c.force_disable_cache,
                    validate,
                )?;
            let mut result = ProviderProfile::from(profile);
            result.record(proof);
            Ok(result)
        } else {
            validate(&local(&self.root, url, 1024 * 1024)?).map(ProviderProfile::from)
        }
    }
    pub fn bytes(&self, url: &str, c: &Config, agent: Option<&str>) -> Result<Vec<u8>> {
        self.bytes_for(url, c, agent, Purpose::Provider)
    }
    pub fn bytes_for(
        &self,
        url: &str,
        c: &Config,
        agent: Option<&str>,
        purpose: Purpose,
    ) -> Result<Vec<u8>> {
        if purpose == Purpose::ServerTexture {
            Policy::for_config(c).validate(url, purpose)?;
        }
        if let Some(data) = url.strip_prefix("data:image/png;base64,") {
            if data.len() > texture::MAX_BYTES * 4 / 3 + 4 {
                return Err(Error::Invalid("内联纹理过大".into()));
            }
            let data: Vec<_> = data.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
            let bytes = STANDARD
                .decode(&data)
                .or_else(|_| STANDARD_NO_PAD.decode(&data))
                .or_else(|_| URL_SAFE.decode(&data))
                .or_else(|_| URL_SAFE_NO_PAD.decode(&data))
                .map_err(|e| Error::Invalid(e.to_string()))?;
            if bytes.len() > texture::MAX_BYTES {
                return Err(Error::Invalid("内联纹理过大".into()));
            }
            return Ok(bytes);
        }
        if is_http(url) {
            self.http_bytes(url, c, agent, purpose, false)
        } else {
            local(&self.root, url, texture::MAX_BYTES)
        }
    }
    fn http_bytes(
        &self,
        url: &str,
        c: &Config,
        agent: Option<&str>,
        purpose: Purpose,
        check_png: bool,
    ) -> Result<Vec<u8>> {
        self.http
            .with_policy(Policy::for_config(c), purpose)
            .with_png_header_check(check_png)
            .fetch(url, None, agent, 600, c.force_disable_cache)
    }

    pub(crate) fn cape_metadata(
        &self,
        url: &str,
        config: &Config,
        agent: Option<&str>,
        purpose: Purpose,
    ) -> Result<Option<CapeMetadata>> {
        if is_http(url) {
            let policy = Policy::for_config(config);
            let key = CapeRequest {
                url: policy.validate(url, purpose)?.into(),
                trust: serde_json::to_string(&policy)?,
                provider_hosts: policy.provider_hosts.clone(),
                server_texture: purpose == Purpose::ServerTexture,
                disable_cache: config.force_disable_cache,
                agent: crate::network::user_agent(agent),
            };
            let download = || {
                crate::horizon::diagnostics::metadata(false);
                match self.http.with_policy(policy, purpose)
                    .fetch_metadata(url, agent, config.force_disable_cache)
                {
                    Ok((bytes, proof)) => Ok(Some((bytes, Some(proof)))),
                    Err(Error::NotFound) => Ok(None),
                    Err(error) => Err(error),
                }
            };
            let Some(request) = self.shared_cape_request(key) else {
                return download();
            };
            request.get_or_init(download).as_ref().map(Clone::clone).map_err(Error::repeat)
        } else if purpose == Purpose::Provider {
            match local(&self.root, url, texture::cape_animation::MAX_METADATA) {
                Ok(bytes) => Ok(Some((bytes.into(), None))),
                Err(Error::NotFound) => Ok(None),
                Err(error) => Err(error),
            }
        } else {
            Ok(None)
        }
    }

    fn shared_cape_request(&self, key: CapeRequest) -> Option<Arc<CapeResponse>> {
        let mut active = self.cape_requests.lock().ok()?;
        if let Some(request) = active.get(&key).and_then(Weak::upgrade) {
            crate::horizon::diagnostics::metadata(true);
            return Some(request);
        }
        // Retain only overlapping requests. Successful responses and offline
        // fallback are still governed by the ordinary HTTP cache directives.
        active.retain(|_, request| request.strong_count() != 0);
        let request = Arc::new(OnceLock::new());
        active.insert(key, Arc::downgrade(&request));
        Some(request)
    }
}
impl Resolver {
    pub fn server_property(&self, c: &Config, id: Option<u128>, p: &Property) -> Result<Profile> {
        let checked = self.checked_server_property(c, id, p)?;
        if checked.profile.empty() && checked.rejected.iter().any(Option::is_some) {
            return Err(Error::Security("GameProfile 未包含通过校验的纹理槽".into()));
        }
        Ok(checked.profile)
    }

    pub(crate) fn checked_server_property(&self, c: &Config, id: Option<u128>, p: &Property) -> Result<CheckedGameProfile> {
        self.validate_property_slots(c, id, p, || {
            self.http
                .with_policy(Policy::for_config(c), Purpose::Provider)
                .fetch(
                    "https://api.minecraftservices.com/publickeys",
                    None,
                    None,
                    86400,
                    c.force_disable_cache,
                )
        })
    }

    #[cfg(test)]
    pub(crate) fn validate_property(
        &self,
        c: &Config,
        id: Option<u128>,
        p: &Property,
        public_keys: impl FnOnce() -> Result<Vec<u8>>,
    ) -> Result<Profile> {
        self.validate_property_slots(c, id, p, public_keys).map(|checked| checked.profile)
    }

    pub(crate) fn validate_property_slots(
        &self,
        c: &Config,
        id: Option<u128>,
        p: &Property,
        public_keys: impl FnOnce() -> Result<Vec<u8>>,
    ) -> Result<CheckedGameProfile> {
        let mut keys = Vec::new();
        if provider::verify_property(p, &[]) == provider::SignatureStatus::Invalid {
            return Err(Error::Security("textures 签名格式无效".into()));
        }
        if p.signature.is_some() {
            let bytes = public_keys()?;
            let doc: Value = serde_json::from_slice(&bytes)?;
            if let Some(list) = doc.get("profilePropertyKeys").and_then(Value::as_array) {
                for key in list.iter().take(16) {
                    if let Some(value) = key.get("publicKey").and_then(Value::as_str) {
                        if let Ok(key) = STANDARD.decode(value) {
                            if key.len() <= 8192 {
                                keys.push(key);
                            }
                        }
                    }
                }
            }
        }
        match provider::verify_property(p, &keys) {
            provider::SignatureStatus::Invalid => {
                return Err(Error::Security("textures 签名校验失败".into()));
            }
            provider::SignatureStatus::Unavailable => {
                return Err(Error::Security("textures 签名未能验证，拒绝使用".into()));
            }
            _ => {}
        }
        let (mut profile, mut rejected) = provider::property_slots(p, id)?;
        let policy = Policy::for_config(c);
        for (slot, (name, url)) in [
            ("Skin", &mut profile.skin),
            ("Cape", &mut profile.cape),
            ("Elytra", &mut profile.elytra),
        ].into_iter().enumerate() {
            if let Some(value) = url.as_deref()
                && policy.validate(value, Purpose::ServerTexture).is_err()
            {
                *url = None;
                rejected[slot] = Some("纹理 URL 未通过服务器来源策略");
            }
            if let Some(reason) = rejected[slot] {
                log::warn!("Horizon CSL GameProfile 拒绝 {name}：{reason}");
            }
        }
        if rejected[0].is_some() {
            profile.model = Model::Classic;
        }
        Ok(CheckedGameProfile { profile, rejected })
    }
}

fn constrain_cached_server_slots(profile: &mut Profile, origins: &[Origin; 3], server: &Profile) {
    for (index, (cached, current)) in [
        (&mut profile.skin, &server.skin),
        (&mut profile.cape, &server.cape),
        (&mut profile.elytra, &server.elytra),
    ].into_iter().enumerate() {
        if origins[index].server && cached != current {
            *cached = None;
        }
    }
}
pub(super) fn local(root: &Path, url: &str, max_bytes: usize) -> Result<Vec<u8>> {
    let path = root.join(url).canonicalize().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::NotFound
        } else {
            Error::Io(e)
        }
    })?;
    if !path.starts_with(root.canonicalize()?) {
        return Err(Error::Invalid("本地来源超出 CustomSkinLoader 目录".into()));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(max_bytes as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > max_bytes {
        return Err(Error::Invalid("本地文件过大".into()));
    }
    Ok(bytes)
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod cache_tests;
#[cfg(test)]
#[path = "render_tests.rs"]
mod render_tests;

#[cfg(test)]
#[path = "java_cache_merge_tests.rs"]
mod java_cache_merge_tests;

#[cfg(test)]
#[path = "extension_tests.rs"]
mod extension_tests;
