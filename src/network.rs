// SPDX-License-Identifier: GPL-3.0-only
use crate::error::{Error, Result};
use crate::security::{Policy, Purpose};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
#[derive(Clone)]
pub struct Http {
    root: PathBuf,
    cancel: Arc<AtomicBool>,
    task_cancel: Option<Arc<AtomicBool>>,
    tls: Arc<native_tls::TlsConnector>,
    policy: Policy,
    purpose: Purpose,
    max_bytes: usize,
    check_png_header: bool,
    timeout: Duration,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct TextureHop {
    url: String,
    private: bool,
}

impl TextureHop {
    pub(crate) fn allowed(&self, policy: &Policy, purpose: Purpose) -> bool {
        policy.validate(&self.url, purpose).is_ok_and(|url| {
            !self.private || policy.allows_private(&url, purpose)
        })
    }
}

type Route = Option<Vec<TextureHop>>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum HttpProof {
    Verified { version: u32, route: Vec<TextureHop> },
    // Deserialize the historical variants for per-slot recovery. Neither
    // variant establishes authorization under the current rules.
    Route(Vec<TextureHop>),
    LegacyPolicy([u8; 32]),
}

const ROUTE_RULES_VERSION: u32 = 1;

#[cfg(test)]
#[path = "network_upgrade_tests.rs"]
mod upgrade_tests;

impl HttpProof {
    fn checked(route: Route) -> Result<Self> {
        let route = route.ok_or_else(|| Error::Security("远程缓存缺少来源证明".into()))?;
        Ok(Self::Verified { version: ROUTE_RULES_VERSION, route })
    }

    pub(crate) fn allowed(&self, policy: &Policy, purpose: Purpose) -> bool {
        matches!(self, Self::Verified { version, route }
            if *version == ROUTE_RULES_VERSION && route_allowed(route, policy, purpose))
    }
}

fn route_allowed(route: &[TextureHop], policy: &Policy, purpose: Purpose) -> bool {
    !route.is_empty() && route.len() <= 5 && route.iter().all(|hop| hop.allowed(policy, purpose))
}

#[derive(Serialize, Deserialize)]
struct Cached {
    body: String,
    expiry: u64,
    etag: Option<String>,
    last_modified: Option<String>,
    #[serde(default)]
    requires_validation: bool,
    #[serde(default)]
    freshness: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    route: Route,
    #[serde(default)]
    route_rules: u32,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Directives {
    no_store: bool,
    no_cache: bool,
    must_revalidate: bool,
    max_age: Option<u64>,
}

impl Directives {
    fn parse<'a>(headers: impl IntoIterator<Item = &'a str>) -> Self {
        let mut rules = Self::default();
        let mut saw_max_age = false;
        for header in headers {
            let mut quoted = false;
            let mut escaped = false;
            for directive in header.split(|ch| {
                if escaped {
                    escaped = false;
                } else if quoted && ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    quoted = !quoted;
                } else if ch == ',' && !quoted {
                    return true;
                }
                false
            }) {
                let (name, value) = directive
                    .trim()
                    .split_once('=')
                    .unwrap_or((directive.trim(), ""));
                let name = name.trim();
                if name.eq_ignore_ascii_case("no-store") {
                    rules.no_store = true;
                } else if name.eq_ignore_ascii_case("no-cache") {
                    rules.no_cache = true;
                } else if name.eq_ignore_ascii_case("must-revalidate") {
                    rules.must_revalidate = true;
                } else if name.eq_ignore_ascii_case("max-age") {
                    let value = value.trim();
                    let value = value
                        .strip_prefix('"')
                        .and_then(|v| v.strip_suffix('"'))
                        .unwrap_or(value);
                    let ttl = if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                        0
                    } else {
                        value.parse::<u64>().unwrap_or(u64::MAX)
                    };
                    rules.max_age = Some(if saw_max_age { 0 } else { ttl });
                    saw_max_age = true;
                }
            }
        }
        rules
    }

    fn update(&self, cache: &mut Cached, response: &ureq::Response, ttl: u64, now: u64) {
        if response.status() != 304 || response.has("Cache-Control") {
            cache.requires_validation = self.no_cache || self.must_revalidate;
            cache.freshness = Some(if self.no_cache {
                0
            } else {
                self.max_age.unwrap_or(ttl).min(604800)
            });
        }
        let age = response
            .header("Age")
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(0);
        cache.expiry = now.saturating_add(
            cache
                .freshness
                .unwrap_or(ttl.min(604800))
                .saturating_sub(age),
        );
        if let Some(etag) = response.header("ETag") {
            cache.etag = Some(etag.into());
        }
        if let Some(date) = response.header("Last-Modified") {
            cache.last_modified = Some(date.into());
        }
    }
}
impl Http {
    pub fn new(root: PathBuf, cancel: Arc<AtomicBool>) -> Result<Self> {
        // SDK 已链接 ring；使用操作系统 TLS，避免在同进程注册第二份同名本地库。
        let tls = native_tls::TlsConnector::new().map_err(|e| Error::Network(e.to_string()))?;
        Ok(Self {
            root,
            cancel,
            task_cancel: None,
            tls: Arc::new(tls),
            policy: Policy::default(),
            purpose: Purpose::Provider,
            max_bytes: crate::texture::MAX_BYTES,
            check_png_header: false,
            timeout: Duration::from_secs(10),
        })
    }
    pub fn with_policy(&self, policy: Policy, purpose: Purpose) -> Self {
        let mut copy = self.clone();
        copy.policy = policy;
        copy.purpose = purpose;
        copy
    }
    pub(crate) fn with_task_cancel(mut self, cancel: Arc<AtomicBool>) -> Self {
        self.task_cancel = Some(cancel);
        self
    }
    pub(crate) fn with_max_bytes(mut self, max_bytes: usize) -> Self {
        self.max_bytes = max_bytes.min(self.max_bytes);
        self
    }
    pub(crate) fn with_png_header_check(mut self, enabled: bool) -> Self {
        self.check_png_header = enabled;
        self
    }
    fn accepts_body(&self, body: &[u8]) -> bool {
        !self.check_png_header || body.starts_with(crate::texture::PNG_SIGNATURE)
    }
    #[cfg(test)]
    pub(crate) fn with_test_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
    fn checked_call(
        &self,
        url: &str,
        payload: Option<&str>,
        agent: &str,
        cache: Option<&Cached>,
    ) -> Result<(ureq::Response, Vec<TextureHop>)> {
        let mut route = Vec::new();
        let mut current = self.policy.validate(url, self.purpose)?;
        for hop in 0..=4 {
            self.check()?;
            // 连接固定到本次验证过的地址，禁止校验后再次 DNS 解析（rebind）。
            let addresses = current
                .socket_addrs(|| None)
                .map_err(|e| Error::Network(e.to_string()))?;
            if addresses.is_empty() {
                return Err(Error::Network("DNS 没有返回地址".into()));
            }
            let allow_private = self.policy.allows_private(&current, self.purpose);
            for address in &addresses {
                self.policy.validate_ip(address.ip(), allow_private)?;
            }
            route.push(TextureHop {
                url: current.origin().ascii_serialization(),
                private: addresses.iter().any(|address| !crate::security::public_ip(address.ip())),
            });
            let client = ureq::AgentBuilder::new()
                .tls_connector(self.tls.clone())
                .try_proxy_from_env(false)
                .timeout(self.timeout)
                .redirects(0)
                .resolver(move |_: &str| Ok(addresses.clone()))
                .build();
            let mut request = if payload.is_some() {
                client.post(current.as_str())
            } else {
                client.get(current.as_str())
            }
            .set("User-Agent", agent)
            .set("Accept-Encoding", "gzip");
            if hop == 0 {
                if let Some(cache) = cache {
                    if let Some(etag) = &cache.etag {
                        request = request.set("If-None-Match", etag);
                    }
                    if let Some(date) = &cache.last_modified {
                        request = request.set("If-Modified-Since", date);
                    }
                }
            }
            let response = if let Some(payload) = payload {
                request
                    .set("Content-Type", "application/json")
                    .send_string(payload)
            } else {
                request.call()
            };
            let response = match response {
                Ok(r) => r,
                Err(ureq::Error::Status(404 | 410, _)) => return Err(Error::NotFound),
                Err(e) => return Err(Error::Network(e.to_string())),
            };
            if !matches!(response.status(), 301 | 302 | 303 | 307 | 308) {
                return Ok((response, route));
            }
            if hop == 4 {
                return Err(Error::Security("重定向次数超限".into()));
            }
            let location = response
                .header("Location")
                .ok_or_else(|| Error::Network("重定向缺少 Location".into()))?;
            let joined = current
                .join(location)
                .map_err(|_| Error::Security("重定向 URL 无效".into()))?;
            let next = self.policy.validate(joined.as_str(), self.purpose)?;
            if current.scheme() == "https" && next.scheme() != "https" {
                return Err(Error::Security("拒绝 HTTPS 降级重定向".into()));
            }
            if payload.is_some()
                && (next.origin() != current.origin() || !matches!(response.status(), 307 | 308))
            {
                return Err(Error::Security("拒绝转发 POST 到另一来源/方法".into()));
            }
            current = next;
        }
        Err(Error::Security("重定向次数超限".into()))
    }
    pub fn fetch(
        &self,
        url: &str,
        payload: Option<&str>,
        agent: Option<&str>,
        ttl: u64,
        disable: bool,
    ) -> Result<Vec<u8>> {
        self.fetch_at(url, payload, agent, ttl, now(), disable)
    }
    pub fn fetch_at(
        &self,
        url: &str,
        payload: Option<&str>,
        agent: Option<&str>,
        ttl: u64,
        now: u64,
        disable: bool,
    ) -> Result<Vec<u8>> {
        self.fetch_checked_at(url, payload, agent, ttl, now, disable, true, "", |bytes| {
            Ok(bytes.to_vec())
        }).map(|(value, _)| value)
    }

    pub(crate) fn fetch_texture<T>(
        &self,
        url: &str,
        agent: Option<&str>,
        disable: bool,
        offline: bool,
        validate: impl FnMut(&[u8]) -> Result<T>,
    ) -> Result<(T, HttpProof)> {
        self.fetch_checked_at(url, None, agent, 600, now(), disable, offline, "texture", validate)
            .and_then(|(value, route)| Ok((value, HttpProof::checked(route)?)))
    }

    pub(crate) fn fetch_metadata(
        &self, url: &str, agent: Option<&str>, disable: bool,
    ) -> Result<(Arc<[u8]>, HttpProof)> {
        self.clone()
            .with_max_bytes(crate::texture::cape_animation::MAX_METADATA)
            .fetch_checked_at(url, None, agent, 600, now(), disable, true, "metadata", |bytes| {
                Ok(Arc::from(bytes))
            })
            .and_then(|(value, route)| Ok((value, HttpProof::checked(route)?)))
    }

    pub(crate) fn fetch_profile<T>(
        &self,
        url: &str,
        payload: Option<&str>,
        agent: Option<&str>,
        disable: bool,
        validate: impl FnMut(&[u8]) -> Result<T>,
    ) -> Result<(T, HttpProof)> {
        self.clone().with_max_bytes(1024 * 1024).fetch_checked_at(
            url,
            payload,
            agent,
            90,
            now(),
            disable,
            true,
            "profile",
            validate,
        ).and_then(|(value, route)| Ok((value, HttpProof::checked(route)?)))
    }

    fn fetch_checked_at<T>(
        &self,
        url: &str,
        payload: Option<&str>,
        agent: Option<&str>,
        ttl: u64,
        now: u64,
        disable: bool,
        allow_stale: bool,
        cache_scope: &str,
        mut validate: impl FnMut(&[u8]) -> Result<T>,
    ) -> Result<(T, Route)> {
        self.check()?;
        let original_url = url;
        let validated = self.policy.validate(url, self.purpose)?;
        let url = validated.as_str();
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(Error::Invalid("仅支持 HTTP 和 HTTPS 网络来源".into()));
        }
        let user_agent = user_agent(agent);
        let policy_key = serde_json::to_string(&self.policy)?;
        // 按实际信任域隔离经重定向取得的 Profile 和纹理。
        let scope = if cache_scope == "metadata" {
            format!("\nmetadata:{}", serde_json::to_string(&self.policy.provider_hosts)?)
        } else if !cache_scope.is_empty() && self.purpose == Purpose::Provider {
            format!(
                "\n{cache_scope}:{}",
                serde_json::to_string(&self.policy.provider_hosts)?
            )
        } else {
            String::new()
        };
        let file_for = |agent: &str| {
            self.root.join(format!(
                "{:x}.cache",
                Sha256::digest(format!(
                    "{url}\n{agent}\n{policy_key}\n{}{scope}",
                    self.purpose == Purpose::ServerTexture,
                ))
            ))
        };
        let file = file_for(&user_agent);
        let versions: &[&str] = if scope.is_empty() {
            &[
                "0.2.8",
                "0.2.7-rc.1+compat.6",
                "0.2.7+compat.1",
                "0.2.7",
                "0.2.6+compat.11",
                "0.2.6+compat.10",
                "0.2.6+compat.9",
                "0.2.6+compat.8",
                "0.2.6+compat.7",
                "0.2.6+compat.6",
                "0.2.6+compat.5",
                "0.2.6+compat.4",
                "0.2.6+compat.3",
                "0.2.6+compat.2",
                "0.2.6+compat.1",
                "0.2.6",
                "0.2.5",
                "0.2.4",
                "0.2.3",
                "0.2.2",
                "0.2.1",
                "0.2.0",
            ]
        } else if cache_scope == "texture" {
            &[
                "0.2.8",
                "0.2.7-rc.1+compat.6",
                "0.2.7+compat.1",
                "0.2.7",
                "0.2.6+compat.11",
                "0.2.6+compat.10",
            ]
        } else if cache_scope == "profile" {
            &["0.2.8", "0.2.7-rc.1+compat.6", "0.2.7+compat.1", "0.2.7", "0.2.6+compat.11"]
        } else if cache_scope == "metadata" {
            &["0.2.8"]
        } else {
            &[]
        };
        // 只有默认 UA 或包含默认 UA 占位符的模板随版本变化。
        let previous = versions
            .iter()
            .filter_map(|&version| {
                let old_agent = user_agent_for_version(agent, version);
                if version == "0.2.0" {
                    Some(self.root.join(format!(
                        "{:x}.cache",
                        Sha256::digest(format!("{original_url}\n{old_agent}"))
                    )))
                } else {
                    (old_agent != user_agent).then(|| file_for(&old_agent))
                }
            })
            .collect::<Vec<_>>();
        let cache = if disable || payload.is_some() {
            None
        } else {
            // 历史缓存仅在当前 URL 策略校验后读取，0.2.1 起的键还包含信任策略与用途。
            std::iter::once(&file).chain(&previous).find_map(|path| {
                let input = std::fs::File::open(path).ok()?;
                let limit = self.max_bytes as u64 * 4 / 3 + 8192;
                serde_json::from_reader::<_, Cached>(input.take(limit)).ok().filter(|cached| {
                    let current = cached.route_rules == ROUTE_RULES_VERSION
                        && cached.route.as_ref().is_some_and(|route| {
                            route_allowed(route, &self.policy, self.purpose)
                        });
                    if !current {
                        log::debug!("Horizon CSL 跳过缺失来源、旧规则版本或不再获授权的远程缓存");
                    }
                    current
                })
            })
        };
        // 只用可解码的缓存正文发送条件请求，避免反复收到指向坏图的 304。
        let cached_value = cache
            .as_ref()
            .and_then(|c| STANDARD.decode(&c.body).ok())
            .filter(|b| b.len() <= self.max_bytes && self.accepts_body(b))
            .and_then(|bytes| validate(&bytes).ok())
            .map(|value| (value, cache.as_ref().and_then(|cached| cached.route.clone())));
        // no-cache 和零有效期要求逐次验证，校时回拨不能使它们重新变新。
        if cache
            .as_ref()
            .is_some_and(|c| c.freshness != Some(0) && c.expiry > now)
        {
            if let Some(value) = cached_value {
                return Ok(value);
            }
        }
        let mut error = String::new();
        'attempt: for _ in 0..2 {
            self.check()?;
            let response = self.checked_call(
                url,
                payload,
                &user_agent,
                cache.as_ref().filter(|_| cached_value.is_some()),
            );
            let (response, route) = match response {
                Ok(r) => r,
                Err(Error::NotFound) if cache_scope == "profile" => {
                    if !disable && payload.is_none() {
                        for path in std::iter::once(&file).chain(&previous) {
                            self.remove_cached(path);
                        }
                    }
                    return Err(Error::NotFound);
                }
                Err(e @ (Error::Security(_) | Error::NotFound | Error::Cancelled)) => {
                    return Err(e);
                }
                Err(e) => {
                    error = e.to_string();
                    continue;
                }
            };
            let rules = Directives::parse(response.all("Cache-Control"));
            if rules.no_store && payload.is_none() {
                for path in std::iter::once(&file).chain(&previous) {
                    self.remove_cached(path);
                }
            }
            if response.status() == 304 {
                if let (Some(mut cache), Some(value)) = (cache, cached_value) {
                    if !rules.no_store {
                        rules.update(&mut cache, &response, ttl, now);
                        self.save(&file, &cache);
                    }
                    return Ok(value);
                }
                return Err(Error::Network("服务器返回 304，但本地缓存不存在".into()));
            }
            if cache_scope == "profile" && response.status() == 204 {
                if !disable && payload.is_none() {
                    for path in std::iter::once(&file).chain(&previous) {
                        self.remove_cached(path);
                    }
                }
                return Err(Error::NotFound);
            }
            if response
                .header("Content-Length")
                .and_then(|s| s.parse::<usize>().ok())
                .is_some_and(|n| n > self.max_bytes)
            {
                return Err(Error::Invalid(format!("下载超过 {} 字节", self.max_bytes)));
            }
            let gzip = if matches!(response.status(), 204 | 205) {
                false
            } else {
                let encodings = response.all("Content-Encoding");
                let header_count = response.headers_names().iter()
                    .filter(|name| name.eq_ignore_ascii_case("Content-Encoding"))
                    .count();
                match (header_count, encodings.as_slice()) {
                    (0, []) => false,
                    (1, [encoding]) if encoding.eq_ignore_ascii_case("identity") => false,
                    (1, [encoding]) if encoding.eq_ignore_ascii_case("gzip") => true,
                    _ => return Err(Error::Invalid("Content-Encoding 无效或不受支持".into())),
                }
            };
            let mut metadata = Cached {
                body: String::new(),
                expiry: 0,
                etag: None,
                last_modified: None,
                requires_validation: false,
                freshness: None,
                route: Some(route),
                route_rules: ROUTE_RULES_VERSION,
            };
            rules.update(&mut metadata, &response, ttl, now);
            let mut reader = response.into_reader();
            let mut out = Vec::new();
            let mut buffer = [0u8; 8192];
            loop {
                self.check()?;
                let read = match reader.read(&mut buffer) {
                    Ok(read) => read,
                    Err(failure) => {
                        error = failure.to_string();
                        continue 'attempt;
                    }
                };
                if read == 0 {
                    break;
                }
                if out.len() + read > self.max_bytes {
                    return Err(Error::Invalid(format!("下载超过 {} 字节", self.max_bytes)));
                }
                out.extend_from_slice(&buffer[..read]);
            }
            if gzip {
                out = self.decode_gzip(&out)?;
            }
            // 校验解码后的正文再缓存，304 不需要重新解压。
            if !self.accepts_body(&out) {
                return Err(Error::NotFound);
            }
            let value = validate(&out)?;
            if !disable && payload.is_none() && !rules.no_store {
                metadata.body = STANDARD.encode(&out);
                self.save(&file, &metadata);
            }
            return Ok((value, metadata.route));
        }
        if allow_stale
            && !cache.is_some_and(|entry| entry.requires_validation)
            && let Some(value) = cached_value
        {
            return Ok(value);
        }
        Err(Error::Network(error))
    }
    fn decode_gzip(&self, wire: &[u8]) -> Result<Vec<u8>> {
        let mut reader = flate2::bufread::MultiGzDecoder::new(wire);
        let mut decoded = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            self.check()?;
            let read = reader.read(&mut buffer)
                .map_err(|err| Error::Invalid(format!("gzip 响应无效: {err}")))?;
            if read == 0 {
                return Ok(decoded);
            }
            if decoded.len() + read > self.max_bytes {
                return Err(Error::Invalid(format!("gzip 解压超过 {} 字节", self.max_bytes)));
            }
            decoded.extend_from_slice(&buffer[..read]);
        }
    }

    fn check(&self) -> Result<()> {
        if self.cancel.load(Ordering::Acquire)
            || self
                .task_cancel
                .as_ref()
                .is_some_and(|stop| stop.load(Ordering::Acquire))
        {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }
    fn save(&self, path: &std::path::Path, cache: &Cached) {
        match crate::cache_file::write_json(path, cache) {
            Ok(()) => self.clean(),
            Err(error) => log::warn!("Horizon CSL HTTP 缓存写入失败：{error}"),
        }
    }
    fn remove_cached(&self, path: &std::path::Path) {
        if let Err(error) = std::fs::remove_file(path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("Horizon CSL 无法移除 HTTP 缓存：{error}");
        }
    }
    fn clean(&self) {
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return;
        };
        let mut files: Vec<_> = entries
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|s| s == "cache"))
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
            if bytes <= 256 * 1024 * 1024 && count <= 4096 {
                break;
            }
            if std::fs::remove_file(path).is_ok() {
                bytes = bytes.saturating_sub(size);
                count = count.saturating_sub(1);
            }
        }
    }

    pub(crate) fn clean_on_start(&self, config: &crate::config::Config) {
        // CSL v15.1 在启用自动清理且未启用离线 ProfileCache 时清除网络/纹理缓存。
        if !config.enable_cache_auto_clean || config.enable_local_profile_cache {
            return;
        }
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(key) = name.to_str().and_then(|name| name.strip_suffix(".cache")) else {
                continue;
            };
            if key.len() == 64
                && key.bytes().all(|byte| byte.is_ascii_hexdigit())
                && entry.file_type().is_ok_and(|kind| kind.is_file())
                && let Err(error) = std::fs::remove_file(entry.path())
            {
                log::warn!("Horizon CSL HTTP 自动清理失败：{error}");
            }
        }
    }
}
#[cfg(test)]
thread_local! { pub(crate) static TEST_WALL_SECONDS: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) }; }

pub fn now() -> u64 {
    #[cfg(test)]
    if let Some(seconds) = TEST_WALL_SECONDS.get() {
        return seconds;
    }

    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_control_handles_multiple_headers_repeated_and_quoted_values() {
        assert_eq!(
            Directives::parse(["PUBLIC, Max-Age = \"120\""]).max_age,
            Some(120)
        );
        assert_eq!(
            Directives::parse(["max-age=120", "max-age=30"]).max_age,
            Some(0)
        );
        assert_eq!(Directives::parse(["max-age=-1"]).max_age, Some(0));
        assert_eq!(Directives::parse(["max-age=invalid"]).max_age, Some(0));
        assert_eq!(Directives::parse(["private"]).max_age, None);
        assert!(!Directives::parse(["extension=\"notes, no-store\""]).no_store);
        assert!(Directives::parse(["private", "no-store"]).no_store);
        assert!(Directives::parse(["No-Cache=\"ETag, Date\""]).no_cache);
        assert!(Directives::parse(["max-age=12, must-revalidate"]).must_revalidate);
    }

    #[test]
    fn startup_cleanup_requires_the_toggle_and_respects_offline_profile_cache() {
        let dir = crate::test_suite::tempfile::tempdir().unwrap();
        let http = Http::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let owned = dir.path().join(format!("{}.cache", "a".repeat(64)));
        let other = dir.path().join("Java.cache");
        std::fs::write(&owned, b"owned").unwrap();
        std::fs::write(&other, b"other").unwrap();
        let mut config = crate::config::Config::default();
        http.clean_on_start(&config);
        assert!(owned.is_file());
        config.enable_cache_auto_clean = true;
        config.enable_local_profile_cache = true;
        http.clean_on_start(&config);
        assert!(owned.is_file());
        config.enable_local_profile_cache = false;
        http.clean_on_start(&config);
        assert!(!owned.exists());
        assert_eq!(std::fs::read(other).unwrap(), b"other");
    }
}
pub fn user_agent(value: Option<&str>) -> String {
    user_agent_for_version(value, env!("CARGO_PKG_VERSION"))
}

fn user_agent_for_version(value: Option<&str>, version: &str) -> String {
    let default = format!("Horizon-CSL/{version} (Minecraft/26.3; CSL/15.1; Rust)");
    value.map_or_else(
        || default.clone(),
        |s| {
            s.replace("{DEFAULT_USER_AGENT}", &default)
                .replace("{CSL_VERSION}", "15.1")
                .replace("{MINECRAFT_VERSION}", "26.3")
                .replace("{MOD_LOADER_NAME}", "Horizon")
                .replace("{MOD_LOADER_VERSION}", crate::HORIZON_BUILD)
                .replace("{JAVA_VERSION}", "not-applicable")
        },
    )
}

#[test]
fn final_fixes_unverified_http_cache_never_supplies_a_503_fallback() {
    use crate::test_suite::{network_tests::responses, tempfile, trust_local};
    for omit in ["route", "route_rules"] {
        let (addr, fixture) = responses(vec![
            ("503 Service Unavailable", vec![]), ("503 Service Unavailable", vec![]),
            ("200 OK", b"verified".to_vec()),
        ]);
        let root = tempfile::tempdir().unwrap();
        let mut config = crate::config::Config::default();
        trust_local(&mut config, addr);
        let policy = Policy::for_config(&config);
        let url = format!("http://{addr}/old.png");
        let policy_key = serde_json::to_string(&policy).unwrap();
        let path = root.path().join(format!("{:x}.cache", Sha256::digest(
            format!("{}\n{}\n{}\nfalse",url,user_agent(None),policy_key)
        )));
        let mut stale = serde_json::json!({
            "body":STANDARD.encode(b"legacy"),"expiry":99999,
            "etag":"\"legacy\"","last_modified":null,
            "route":[{"url":format!("http://{addr}"),"private":true}],
            "route_rules":ROUTE_RULES_VERSION
        });
        stale.as_object_mut().unwrap().remove(omit);
        let old = serde_json::to_vec(&stale).unwrap();
        std::fs::write(&path, &old).unwrap();
        let http = Http::new(root.path().into(),Arc::new(AtomicBool::new(false))).unwrap()
            .with_policy(policy,Purpose::Provider);
        assert!(matches!(http.fetch_at(&url,None,None,30,10,false),Err(Error::Network(_))));
        assert_eq!(std::fs::read(&path).unwrap(),old);
        assert_eq!(http.fetch_at(&url,None,None,30,11,false).unwrap(), b"verified");
        let replaced: Cached = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(replaced.route_rules,ROUTE_RULES_VERSION);
        assert_eq!(replaced.route.unwrap().len(),1);
        assert_eq!(http.fetch_at(&url,None,None,30,12,false).unwrap(), b"verified");
        let requests = fixture.join().unwrap();
        assert_eq!(requests.len(),3);
        assert!(requests.iter().all(|r| !r.to_ascii_lowercase().contains("if-none-match:")));
    }
}
