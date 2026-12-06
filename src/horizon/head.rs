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
        if let Some(properties) = data.get("properties") {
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
