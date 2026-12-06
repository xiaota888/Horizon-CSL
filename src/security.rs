// SPDX-License-Identifier: GPL-3.0-only
#[cfg(not(target_arch = "wasm32"))]
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct HostTrust {
    pub host: String,
    pub ports: Vec<u16>,
    pub allow_http: bool,
    pub allow_private: bool,
    pub server_textures: bool,
}
impl Default for HostTrust {
    fn default() -> Self {
        Self {
            host: String::new(),
            ports: vec![443],
            allow_http: false,
            allow_private: false,
            server_textures: false,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Policy {
    pub trusted_hosts: Vec<HostTrust>,
    #[serde(skip)]
    pub provider_hosts: Vec<String>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Provider,
    ServerTexture,
}
#[cfg(not(target_arch = "wasm32"))]
impl Policy {
    pub fn for_config(config: &crate::config::Config) -> Self {
        let mut p = config.horizon_security.clone();
        for s in config.loadlist.iter().filter(|s| s.enabled()) {
            for key in ["root", "apiRoot", "sessionRoot", "skin", "cape", "elytra"] {
                if let Some(root) = s.text(key) {
                    if let Ok(u) = url::Url::parse(root) {
                        if let Some(h) = u.host_str() {
                            p.provider_hosts.push(h.to_ascii_lowercase());
                        }
                    }
                }
            }
        }
        p.provider_hosts.extend(
            [
                "api.mojang.com",
                "sessionserver.mojang.com",
                "api.minecraftservices.com",
                "textures.minecraft.net",
            ]
            .map(str::to_owned),
        );
        p.provider_hosts.sort_unstable();
        p.provider_hosts.dedup();
        p
    }
    pub fn validate(&self, text: &str, purpose: Purpose) -> Result<url::Url> {
        let u = http_identity(text)?;
        let host = u.host_str().expect("normalized HTTP URL has a host").to_ascii_lowercase();
        let port = u
            .port_or_known_default()
            .ok_or_else(|| Error::Security("仅允许 HTTP/HTTPS".into()))?;
        let trust = self.trusted_hosts.iter().find(|t| {
            t.host.eq_ignore_ascii_case(&host)
                && t.ports.contains(&port)
                && (purpose == Purpose::Provider || t.server_textures)
        });
        if !matches!(u.scheme(), "http" | "https")
            || u.scheme() == "http" && !trust.is_some_and(|t| t.allow_http)
        {
            return Err(Error::Security("HTTP 需要逐主机显式信任".into()));
        }
        let built_in = if purpose == Purpose::ServerTexture {
            host == "textures.minecraft.net" && port == 443
        } else {
            self.provider_hosts.iter().any(|h| h == &host) && port == 443
        };
        if !built_in && trust.is_none() {
            return Err(Error::Security(format!("主机未被信任：{host}:{port}")));
        }
        if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
            self.validate_ip(ip, trust.is_some_and(|t| t.allow_private))?;
        }
        if matches!(host.as_str(), "localhost" | "localhost.localdomain")
            && !trust.is_some_and(|t| t.allow_private)
        {
            return Err(Error::Security("本机地址被拒绝".into()));
        }
        Ok(u)
    }
    pub fn validate_ip(&self, ip: IpAddr, allow_private: bool) -> Result<()> {
        if !allow_private && !public_ip(ip) {
            return Err(Error::Security("非公网目标地址被拒绝".into()));
        }
        Ok(())
    }
    pub fn allows_private(&self, url: &url::Url, purpose: Purpose) -> bool {
        self.trusted_hosts.iter().any(|t| {
            Some(t.host.to_ascii_lowercase()) == url.host_str().map(str::to_ascii_lowercase)
                && url
                    .port_or_known_default()
                    .is_some_and(|p| t.ports.contains(&p))
                && t.allow_private
                && (purpose == Purpose::Provider || t.server_textures)
        })
    }
}
/// The serialized URL is both the HTTP target and its identity. Preserve query
/// order and escaped bytes exactly as sent; do not decode path separators.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn http_identity(text: &str) -> Result<url::Url> {
    let mut url = url::Url::parse(text).map_err(|_| Error::Security("纹理 URL 无效".into()))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(Error::Security("仅允许带主机的 HTTP/HTTPS URL".into()));
    }
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(Error::Security("URL 不允许凭据或 fragment".into()));
    }
    if url.host_str() == Some("textures.minecraft.net") && url.scheme() == "http" && url.port().is_none() {
        url.set_scheme("https").map_err(|_| Error::Security("URL scheme 无效".into()))?;
    }
    Ok(url)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn is_http(text: &str) -> bool {
    text.split_once(':').is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
    })
}

/// 特殊用途地址默认拒绝，不只检查 RFC1918。
pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            // IANA IPv4 Special-Purpose Registry (2025-10-09). Apply the two
            // globally reachable exceptions within the IETF /24 first.
            if matches!(o, [192, 0, 0, 9 | 10]) {
                return true;
            }
            !(o[0] == 0
                || o[0] == 10
                || o[0] == 127
                || o[0] >= 224 // multicast (/4), reserved (/4) and broadcast
                || o[0] == 169 && o[1] == 254
                || o[0] == 172 && (16..=31).contains(&o[1])
                || matches!(o, [192, 168, _, _] | [192, 0, 0 | 2, _])
                || matches!(o, [192, 88, 99, _]) // terminated 6to4 block and non-global 6a44
                || o[0] == 100 && (64..=127).contains(&o[1])
                || o[0] == 198 && (o[1] == 18 || o[1] == 19 || o[1] == 51 && o[2] == 100)
                || o[0] == 203 && o[1] == 0 && o[2] == 113)
        }
        IpAddr::V6(a) => {
            if a.to_ipv4_mapped().is_some() {
                return false;
            }
            let s = a.segments();
            (s[0] & 0xe000) == 0x2000
                && s[0] != 0x2002
                // IANA / RFC 9637：3fff:0000:: 至 3fff:0fff:ffff:... 为文档用途。
                && !(s[0] == 0x3fff && s[1] & 0xf000 == 0)
                && !(s[0] == 0x2001 && (s[1] <= 0x1ff || s[1] == 0xdb8))
        }
    }
}
