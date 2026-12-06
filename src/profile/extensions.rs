// SPDX-License-Identifier: GPL-3.0-only
//! Versioned, data-only providers. Descriptors do not execute code or make requests.
use crate::{
    config::{Config, Source, provider_extension_id},
    error::{Error, Result},
    profile::{Model, Profile},
};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Descriptor {
    schema: u32,
    name: String,
    priority: i32,
    request_path: String,
    textures: Fields,
    model: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fields {
    skin: Option<String>,
    cape: Option<String>,
    elytra: Option<String>,
}

impl Descriptor {
    pub(super) fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let descriptor: Self = serde_json::from_slice(bytes)?;
        let fields = [&descriptor.textures.skin, &descriptor.textures.cape, &descriptor.textures.elytra];
        if descriptor.schema != 1
            || descriptor.name.trim().is_empty()
            || descriptor.name.len() > 100
            || descriptor.name.chars().any(char::is_control)
            || !(-1000..=1000).contains(&descriptor.priority)
            || descriptor.request_path.len() > 1024
            || !descriptor.request_path.contains("{USERNAME}")
            || descriptor.request_path.starts_with('/')
            || descriptor.request_path.contains("..")
            || !descriptor.request_path.replace("{USERNAME}", "").bytes().all(|b|
                b.is_ascii_alphanumeric() || b"/_.-?=&".contains(&b))
            || fields.iter().all(|field| field.is_none())
            || fields.into_iter().chain([&descriptor.model]).flatten().any(|p| !valid_pointer(p))
        {
            return Err(Error::Invalid("Provider 插件描述符无效".into()));
        }
        Ok(descriptor)
    }

    pub(super) fn endpoint(&self, root: &str, name: &str) -> Result<String> {
        let root = url::Url::parse(root)
            .map_err(|_| Error::Invalid("Provider 插件要求 HTTP/HTTPS API Root".into()))?;
        if !matches!(root.scheme(), "http" | "https")
            || root.host_str().is_none()
            || !root.username().is_empty()
            || root.password().is_some()
            || root.query().is_some()
            || root.fragment().is_some()
            || !root.path().ends_with('/')
        {
            return Err(Error::Invalid("Provider 插件 API Root 必须有主机、以 / 结尾且不含凭据、查询或片段".into()));
        }
        Ok(format!("{root}{}", self.request_path.replace("{USERNAME}", name)))
    }

    pub(super) fn parse(&self, response: &Value) -> Result<Profile> {
        if !response.is_object() {
            return Err(Error::Invalid("Provider 插件响应必须是 JSON 对象".into()));
        }
        let field = |pointer: &Option<String>| -> Result<Option<String>> {
            let Some(pointer) = pointer else {
                return Ok(None);
            };
            let mut value = response;
            let mut start = 0;
            while let Some(end) = pointer[start + 1..].find('/') {
                let end = start + end + 1;
                let Some(next) = value.pointer(&pointer[start..end]) else {
                    return Ok(None);
                };
                if next.is_null() {
                    return Ok(None);
                }
                if !next.is_object() && !next.is_array() {
                    return Err(Error::Invalid("Provider 插件 JSON 路径的父字段类型无效".into()));
                }
                value = next;
                start = end;
            }
            let Some(value) = value.pointer(&pointer[start..]) else {
                return Ok(None);
            };
            match value {
                Value::Null => Ok(None),
                Value::String(s) if s.is_empty() => Ok(None),
                Value::String(s) => Ok(Some(s.to_owned())),
                _ => Err(Error::Invalid("Provider 插件字段必须是字符串".into())),
            }
        };
        let model = match field(&self.model)?.as_deref() {
            Some("slim") => Model::Slim,
            Some("classic") | Some("default") => Model::Classic,
            _ => Model::Auto,
        };
        Ok(Profile {
            skin: field(&self.textures.skin)?,
            cape: field(&self.textures.cape)?,
            elytra: field(&self.textures.elytra)?,
            model,
        })
    }
}

fn valid_pointer(p: &str) -> bool {
    p.starts_with('/')
        && p.len() <= 256
        && !p.chars().any(char::is_control)
        && p.bytes().enumerate().all(|(i, c)| c != b'~' || matches!(p.as_bytes().get(i+1),Some(b'0'|b'1')))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DescriptorState {
    Valid([u8; 32]),
    Missing,
    Invalid,
    Unavailable,
}

#[derive(Default)]
pub(crate) struct Registry {
    items: BTreeMap<String, (DescriptorState, Option<Descriptor>)>,
}

impl Registry {
    pub(crate) fn load(root: &Path, config: &Config) -> Self {
        let mut out = Self::default();
        for source in config.loadlist.iter().filter(|s| s.enabled()) {
            let Some(id) = provider_extension_id(&source.api) else { continue };
            if out.items.contains_key(id) {
                continue;
            }
            let path = format!("ProviderPlugins/{id}.json");
            let found = match super::resolver::local(root, &path, 16 * 1024) {
                Ok(bytes) => match Descriptor::from_bytes(&bytes) {
                    Ok(desc) => (DescriptorState::Valid(Sha256::digest(bytes).into()), Some(desc)),
                    Err(_) => (DescriptorState::Invalid, None),
                },
                Err(Error::NotFound) if !root.is_dir() => (DescriptorState::Unavailable, None),
                Err(Error::NotFound) => (DescriptorState::Missing, None),
                Err(Error::Io(_)) => (DescriptorState::Unavailable, None),
                Err(_) => (DescriptorState::Invalid, None),
            };
            out.items.insert(id.into(), found);
        }
        out
    }

    pub(crate) fn scope(&self) -> String {
        if self.items.is_empty() {
            return String::new();
        }
        let mut hash = Sha256::new();
        for (id, (state, _)) in &self.items {
            hash.update([id.len() as u8]);
            hash.update(id.as_bytes());
            match state {
                DescriptorState::Valid(bytes) => {
                    hash.update([0]);
                    hash.update(bytes);
                }
                DescriptorState::Missing => hash.update([1]),
                DescriptorState::Invalid => hash.update([2]),
                DescriptorState::Unavailable => hash.update([3]),
            }
        }
        format!(":providers:{:x}", hash.finalize())
    }

    pub(crate) fn state(&self, source: &Source) -> Option<DescriptorState> {
        let id = provider_extension_id(&source.api)?;
        Some(self.items.get(id).map_or(DescriptorState::Missing, |(state, _)| *state))
    }

    pub(crate) fn fingerprint(&self, source: &Source) -> Option<[u8; 32]> {
        let fingerprint = source.fingerprint();
        match self.state(source) {
            None => Some(fingerprint),
            Some(DescriptorState::Valid(descriptor)) => {
                let mut hash = Sha256::new();
                hash.update(fingerprint);
                hash.update(descriptor);
                Some(hash.finalize().into())
            }
            _ => None,
        }
    }

    pub(super) fn get(&self, source: &Source) -> Result<&Descriptor> {
        let id = provider_extension_id(&source.api).expect("declared Provider extension");
        match self.items.get(id) {
            Some((DescriptorState::Valid(_), Some(desc))) => Ok(desc),
            Some((DescriptorState::Invalid, _)) => Err(Error::Invalid("Provider 描述符无效".into())),
            Some((DescriptorState::Unavailable, _)) => Err(Error::Network("Provider 描述符暂时无法读取".into())),
            _ => Err(Error::Security("Provider 描述符已卸载或未安装".into())),
        }
    }
}

