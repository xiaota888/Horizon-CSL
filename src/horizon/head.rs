// SPDX-License-Identifier: GPL-3.0-only
use super::Identity;
use crate::error::{Error, Result};
use crate::profile::Property;
use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct HeadProfile {
    pub id: Option<u128>,
    pub name: Option<String>,
    pub property: Option<Property>,
}

impl HeadProfile {
    pub fn parse_json(json: &str) -> Result<Self> {
        Self::parse(&serde_json::from_str(json)?)
    }

    pub fn parse(value: &Value) -> Result<Self> {
        if let Some(name) = value.as_str() {
            return Ok(Self {
                name: parse_name(name)?,
                ..Self::default()
            });
        }
        let data = value
            .as_object()
            .ok_or_else(|| Error::Invalid("头颅 Profile 不是对象".into()))?;
        let name = data
            .get("name")
            .map(|v| {
                let name = v
                    .as_str()
                    .ok_or_else(|| Error::Invalid("头颅名称无效".into()))?;
                // 旧 Authlib 用一个空格表示无名 Profile，仍需继续解析内联属性。
                if name == " " {
                    Ok(None)
                } else {
                    parse_name(name)
                }
            })
            .transpose()?
            .flatten();
        let id = data.get("id").map(parse_id).transpose()?;
        let mut property = None;
        if let Some(Value::Object(map)) = data.get("properties") {
            // ResolvableProfile 的另一种存档格式只允许无签名字符串列表。
            if map.len() > 64 || (map.is_empty() && name.is_none() && id.is_none()) {
                return Err(Error::Invalid("头颅属性映射无效".into()));
            }
            let mut remaining = 64usize;
            for (key, values) in map {
                let values = values
                    .as_array()
                    .filter(|list| list.len() <= remaining && (key != "textures" || !list.is_empty()))
                    .ok_or_else(|| Error::Invalid("头颅属性列表无效".into()))?;
                remaining -= values.len();
                for value in values {
                    let text = value
                        .as_str()
                        .filter(|s| s.len() <= 65536)
                        .ok_or_else(|| Error::Invalid("头颅属性值无效".into()))?;
                    if key == "textures" {
                        if property.is_some() {
                            return Err(Error::Invalid("头颅有重复的 textures Property".into()));
                        }
                        property = Some(Property {
                            name: key.clone(),
                            value: text.to_owned(),
                            signature: None,
                        });
                    }
                }
            }
        } else if let Some(properties) = data.get("properties") {
            let entries = properties
                .as_array()
                .filter(|list| list.len() <= 64)
                .ok_or_else(|| Error::Invalid("头颅 properties 无效".into()))?;
            for entry in entries {
                if entry.get("name").and_then(Value::as_str) != Some("textures") {
                    continue;
                }
                if property.is_some() {
                    return Err(Error::Invalid("头颅有重复的 textures Property".into()));
                }
                let value = entry
                    .get("value")
                    .and_then(Value::as_str)
                    .filter(|s| s.len() <= 65536)
                    .ok_or_else(|| Error::Invalid("头颅纹理属性无效".into()))?;
                let signature = entry
                    .get("signature")
                    .map(|v| {
                        v.as_str()
                            .filter(|s| s.len() <= 8192)
                            .ok_or_else(|| Error::Invalid("头颅纹理签名字段无效".into()))
                    })
                    .transpose()?;
                property = Some(Property {
                    name: "textures".into(),
                    value: value.to_owned(),
                    signature: signature.map(str::to_owned),
                });
            }
        }
        Ok(Self { id, name, property })
    }

    pub fn identity(self) -> Option<Identity> {
        if self.name.is_none() && self.property.is_none() {
            let uuid = self.id?;
            if let Some(snapshot) = super::server_profiles::snapshot(uuid)
                && let Some(name) = parse_name(&snapshot.name).ok().flatten()
            {
                let mut id = Self {
                    id: Some(uuid),
                    name: Some(name),
                    property: snapshot.property,
                }
                .identity()?;
                id.revision = snapshot.revision;
                id.epoch = snapshot.epoch;
                return Some(id);
            }
            if !public_account_uuid(uuid) {
                return None;
            }
        }
        let mut id = Identity::new(self.id.unwrap_or(0), self.name.unwrap_or_default());
        id.head = true;
        if let Some(p) = self.property {
            id.texture_property = Some(p.value);
            id.texture_signature = p.signature;
        }
        Some(id)
    }
}

pub(crate) fn public_account_uuid(id: u128) -> bool {
    let uuid = uuid::Uuid::from_u128(id);
    // Minecraft 离线名用 UUID v3，不能从哈希反查名称。
    uuid.get_variant() == uuid::Variant::RFC4122 && uuid.get_version_num() == 4
}

pub(crate) fn parse_name(name: &str) -> Result<Option<String>> {
    if name.is_empty() {
        return Ok(None);
    }
    if name.len() > 64 || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        return Err(Error::Invalid("头颅的玩家名称无效".into()));
    }
    Ok(Some(name.to_owned()))
}

fn parse_id(id: &Value) -> Result<u128> {
    if let Some(text) = id.as_str() {
        return crate::provider::uuid(text);
    }
    id.as_array()
        .filter(|words| words.len() == 4)
        .and_then(|words| {
            words.iter().try_fold(0u128, |id, word| {
                let word = i32::try_from(word.as_i64()?).ok()?;
                Some((id << 32) | u128::from(word as u32))
            })
        })
        .ok_or_else(|| Error::Invalid("头颅 UUID 无效".into()))
}

// HUD 可能合并多个批次。遍历全部资料，同键冲突时显式清除上帧别名。
pub fn inline_faces<'a, T: 'a>(
    profiles: &'a [T],
    mut resolve: impl FnMut(&'a T) -> (u128, Option<&'a str>, String),
) -> std::collections::HashMap<String, String> {
    let mut faces = std::collections::HashMap::new();
    for profile in profiles {
        let (id, name, location) = resolve(profile);
        for key in [
            Some(format!("id:{id:032x}")),
            name.map(|name| format!("name:{}", name.to_ascii_lowercase())),
        ].into_iter().flatten() {
            faces.entry(key)
                .and_modify(|face: &mut String| {
                    if *face != location {
                        face.clear();
                    }
                })
                .or_insert_with(|| location.clone());
        }
    }
    faces
}

/// 两侧的 serde_json 由不同 crate 实例提供。使用定长写入区，超限时不会构造大字符串。
pub fn parse_bounded(write: impl FnOnce(&mut &mut [u8]) -> bool) -> Option<HeadProfile> {
    const MAX: usize = 96 * 1024;
    thread_local! {
        static BUFFER: std::cell::RefCell<Vec<u8>> = std::cell::RefCell::new(vec![0; MAX]);
    }
    BUFFER.with_borrow_mut(|buffer| {
        let mut free = buffer.as_mut_slice();
        if !write(&mut free) {
            return None;
        }
        let used = MAX - free.len();
        HeadProfile::parse_json(std::str::from_utf8(&buffer[..used]).ok()?).ok()
    })
}

/// 只记失败输入的摘要，不保留原始超大资料。指纹只用于短时跳过重复失败。
#[derive(Default)]
pub struct RejectedHeads {
    keys: std::collections::VecDeque<(u64, std::time::Instant)>,
    hasher: std::collections::hash_map::RandomState,
}

impl RejectedHeads {
    pub fn parse(
        &mut self,
        key: &impl std::hash::Hash,
        write: impl FnOnce(&mut &mut [u8]) -> bool,
    ) -> Option<HeadProfile> {
        use std::hash::BuildHasher;
        let now = std::time::Instant::now();
        while self.keys.front().is_some_and(|(_, expiry)| *expiry <= now) {
            self.keys.pop_front();
        }
        let fingerprint = self.hasher.hash_one(key);
        if self.keys.iter().any(|(id, _)| *id == fingerprint) {
            return None;
        }
        let result = parse_bounded(write);
        if result.is_none() {
            if self.keys.len() == 128 {
                self.keys.pop_front();
            }
            self.keys.push_back((fingerprint, now + std::time::Duration::from_secs(2)));
        }
        result
    }
}
