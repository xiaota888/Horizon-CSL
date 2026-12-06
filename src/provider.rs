// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    error::{Error, Result},
    profile::{Model, Profile},
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use serde_json::Value;
use std::borrow::Cow;
use std::sync::OnceLock;
pub type SignatureVerifier = fn(&[u8], &[u8], &[u8]) -> bool;
static VERIFY: OnceLock<SignatureVerifier> = OnceLock::new();
pub fn install_signature_verifier(verifier: SignatureVerifier) {
    let _ = VERIFY.set(verifier);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureStatus {
    Unsigned,
    Verified,
    Invalid,
    Unavailable,
}
pub fn verify_property(property: &crate::profile::Property, keys: &[Vec<u8>]) -> SignatureStatus {
    let Some(signature) = &property.signature else {
        return SignatureStatus::Unsigned;
    };
    let Ok(signature) = STANDARD.decode(signature) else {
        return SignatureStatus::Invalid;
    };
    if signature.is_empty() {
        return SignatureStatus::Invalid;
    }
    let Some(verifier) = VERIFY.get() else {
        return SignatureStatus::Unavailable;
    };
    if keys.is_empty() {
        return SignatureStatus::Unavailable;
    }
    if keys
        .iter()
        .any(|key| verifier(key, property.value.as_bytes(), &signature))
    {
        SignatureStatus::Verified
    } else {
        SignatureStatus::Invalid
    }
}
pub fn property_profile(property: &crate::profile::Property, uuid: u128) -> Result<Profile> {
    property_profile_for(property, Some(uuid))
}

pub(crate) fn property_profile_for(
    property: &crate::profile::Property,
    uuid: Option<u128>,
) -> Result<Profile> {
    let (profile, rejected) = property_slots(property, uuid)?;
    if let Some(reason) = rejected.into_iter().flatten().next() {
        return Err(Error::Invalid(reason.into()));
    }
    Ok(profile)
}

/// Parse the shared identity envelope before looking at any individual texture.
pub(crate) fn property_slots(
    property: &crate::profile::Property,
    uuid: Option<u128>,
) -> Result<(Profile, [Option<&'static str>; 3])> {
    if property.name != "textures" {
        return Err(Error::Invalid("不是 textures Property".into()));
    }
    if property.value.len() > 1024 * 1024 {
        return Err(Error::Invalid("Profile 纹理属性过大".into()));
    }
    let bytes = STANDARD
        .decode(&property.value)
        .or_else(|_| STANDARD_NO_PAD.decode(&property.value))
        .map_err(|_| Error::Invalid("textures base64 无效".into()))?;
    let payload: Value = serde_json::from_slice(&bytes)?;
    if !payload.is_object() {
        return Err(Error::Invalid("textures payload 不是对象".into()));
    }
    if let Some(id) = payload.get("profileId") {
        let id = id
            .as_str()
            .ok_or_else(|| Error::Invalid("profileId 类型无效".into()))?;
        let actual = self::uuid(id)?;
        if uuid.is_some_and(|expected| expected != actual) {
            return Err(Error::Security(
                "textures profileId 与玩家 UUID 不匹配".into(),
            ));
        }
    } else if uuid.is_some() && property.signature.is_some() {
        return Err(Error::Security("签名 textures 缺少 profileId".into()));
    }
    let mut profile = Profile::default();
    let mut rejected = [None; 3];
    let Some(textures) = payload.get("textures") else {
        return Ok((profile, rejected));
    };
    checked(textures)?;
    let textures = textures
        .as_object()
        .ok_or_else(|| Error::Invalid("textures 字段不是对象".into()))?;
    for (index, (name, output)) in [
        ("SKIN", &mut profile.skin),
        ("CAPE", &mut profile.cape),
        ("ELYTRA", &mut profile.elytra),
    ].into_iter().enumerate() {
        let Some(slot) = textures.get(name) else { continue };
        let Some(url) = slot.as_object()
            .and_then(|slot| slot.get("url"))
            .and_then(Value::as_str)
            .filter(|url| !url.trim().is_empty()) else {
            rejected[index] = Some("缺少有效的纹理 URL 字符串");
            continue;
        };
        if index == 0 {
            let model = object(field(slot, "metadata"), "metadata")
                .and_then(|_| gson_text(field(field(slot, "metadata"), "model"), "model"));
            profile.model = match model {
                Ok(model) => match model.as_deref() {
                    Some("slim") => Model::Slim,
                    Some("auto") => Model::Auto,
                    _ => Model::Classic,
                },
                Err(_) => {
                    rejected[index] = Some("皮肤模型元数据无效");
                    continue;
                }
            };
        }
        *output = Some(url.to_owned());
    }
    Ok((profile, rejected))
}

fn field<'a>(json: &'a Value, key: &str) -> &'a Value {
    json.get(key).unwrap_or(&Value::Null)
}

fn text<'a>(value: &'a Value, key: &str) -> Result<Option<&'a str>> {
    match value {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s).filter(|s| !s.trim().is_empty()).map(String::as_str)),
        _ => Err(Error::Invalid(format!("Profile 的 {key} 字段应为字符串"))),
    }
}

fn gson_text<'a>(value: &'a Value, key: &str) -> Result<Option<Cow<'a, str>>> {
    // Java 的 String adapter 允许数值和布尔值。仅用于纹理 ID 或模型，URL 仍要求字符串。
    match value {
        Value::Number(_) | Value::Bool(_) => Ok(Some(Cow::Owned(value.to_string()))),
        _ => Ok(text(value, key)?.map(Cow::Borrowed)),
    }
}

fn object<'a>(value: &'a Value, key: &str) -> Result<Option<&'a serde_json::Map<String, Value>>> {
    if value.is_null() {
        return Ok(None);
    }
    value
        .as_object()
        .map(Some)
        .ok_or_else(|| Error::Invalid(format!("Profile 的 {key} 字段应为对象")))
}

fn gson_flag(value: &Value, key: &str) -> Result<bool> {
    match value {
        Value::Null => Ok(false),
        Value::Bool(flag) => Ok(*flag),
        Value::String(s) => Ok(s.eq_ignore_ascii_case("true")),
        _ => Err(Error::Invalid(format!("Profile 的 {key} 字段应为布尔值"))),
    }
}
fn checked(json: &Value) -> Result<()> {
    if !json.is_object() {
        return Err(Error::Invalid("皮肤站返回的 Profile 不是 JSON 对象".into()));
    }
    let errno = field(json, "errno");
    if !errno.is_null() {
        let code = errno
            .as_f64()
            .or_else(|| errno.as_str()?.parse::<f64>().ok());
        let code = code
            .filter(|n| n.fract() == 0.0 && *n >= f64::from(i32::MIN) && *n <= f64::from(i32::MAX))
            .ok_or_else(|| Error::Invalid("Profile 的 errno 字段应为整数".into()))?;
        if code != 0.0 {
            return Err(Error::Invalid(format!("皮肤站返回错误码 {}", code as i32)));
        }
    }
    Ok(())
}
fn put(p: &mut Profile, model: &str, url: String, has_skin: &mut bool) {
    match model {
        "default" | "slim" if !*has_skin => {
            p.model = if model == "slim" {
                Model::Slim
            } else {
                Model::Classic
            };
            p.skin = Some(url);
            *has_skin = true;
        }
        "cape" => p.cape = Some(url),
        "elytra" | "elytron" => p.elytra = Some(url),
        _ => {}
    }
}
pub fn parse_custom(root: &str, json: &Value) -> Result<Profile> {
    checked(json)?;
    let mut p = Profile::default();
    let url = |hash: &str| format!("{root}textures/{hash}");
    p.skin = gson_text(field(json, "skin"), "skin")?.as_deref().map(url);
    p.cape = gson_text(field(json, "cape"), "cape")?.as_deref().map(url);
    p.elytra = gson_text(field(json, "elytra"), "elytra")?
        .as_deref()
        .map(url);
    // LinkedHashMap.putAll 保留 skins 先出现的位置，再用 textures 覆盖同名值。
    let mut merged = serde_json::Map::new();
    for key in ["skins", "textures"] {
        if let Some(map) = object(field(json, key), key)? {
            for (k, v) in map {
                gson_text(v, key)?;
                merged.insert(k.clone(), v.clone());
            }
        }
    }
    let mut has_skin = false;
    for (model, hash) in merged {
        if let Some(hash) = gson_text(&hash, "textures")? {
            put(&mut p, &model, url(&hash), &mut has_skin);
        }
    }
    Ok(p)
}
pub fn parse_uni(root: &str, json: &Value) -> Result<Profile> {
    checked(json)?;
    let mut p = Profile::default();
    p.cape = gson_text(field(json, "cape"), "cape")?.map(|s| format!("{root}textures/{s}"));
    let mut has_skin = false;
    let skins = object(field(json, "skins"), "skins")?;
    if let Some(skins) = skins {
        for value in skins.values() {
            gson_text(value, "skins")?;
        }
    }
    let order = field(json, "model_preference");
    if !order.is_null() {
        for model in order
            .as_array()
            .ok_or_else(|| Error::Invalid("Profile 的 model_preference 字段应为数组".into()))?
        {
            let Some(model) = gson_text(model, "model_preference")? else {
                continue;
            };
            if let Some(hash) = skins.and_then(|skins| skins.get(model.as_ref())) {
                let Some(hash) = gson_text(hash, "skins")? else {
                    continue;
                };
                put(
                    &mut p,
                    &model,
                    format!("{root}textures/{hash}"),
                    &mut has_skin,
                );
            }
        }
    }
    Ok(p)
}
pub fn parse_textures(json: &Value) -> Result<Profile> {
    checked(json)?;
    let mut p = Profile::default();
    for (key, slot) in [
        ("SKIN", &mut p.skin),
        ("CAPE", &mut p.cape),
        ("ELYTRA", &mut p.elytra),
    ] {
        let texture = field(json, key);
        if object(texture, key)?.is_some() {
            *slot = text(field(texture, "url"), "url")?.map(str::to_owned);
        }
    }
    // CSL 15.1 ModelManager0.toUserProfile 没有复制 ElyBy 的 ELYTRA；移植版保留它。
    let metadata = field(field(json, "SKIN"), "metadata");
    if object(metadata, "metadata")?.is_some() {
        p.model = match gson_text(field(metadata, "model"), "model")?.as_deref() {
            Some("slim") => Model::Slim,
            Some("auto") => Model::Auto,
            _ => Model::Classic,
        };
    }
    Ok(p)
}
pub fn parse_game_profile(json: &Value) -> Result<Profile> {
    parse_game_profile_for(json, None)
}

pub(crate) fn parse_game_profile_for(json: &Value, id: Option<u128>) -> Result<Profile> {
    let property = if let Some(properties) = json.as_array() {
        let mut found = None;
        for p in properties {
            if object(p, "properties")?.is_none() {
                return Err(Error::Invalid("Profile 的属性不能为 null".into()));
            }
            if text(field(p, "name"), "name")? == Some("textures") {
                found = text(field(p, "value"), "value")?;
                break;
            }
        }
        found
    } else {
        object(json, "properties")?;
        let list = field(json, "textures");
        if list.is_null() {
            None
        } else {
            let values = list
                .as_array()
                .ok_or_else(|| Error::Invalid("Profile 的 textures 属性列表应为数组".into()))?;
            text(values.first().unwrap_or(&Value::Null), "value")?
        }
    };
    let Some(encoded) = property else {
        return Ok(Profile::default());
    };
    if encoded.len() > 1024 * 1024 {
        return Err(Error::Invalid("Profile 纹理属性过大".into()));
    }
    let bytes = STANDARD
        .decode(encoded)
        .or_else(|_| STANDARD_NO_PAD.decode(encoded))
        .map_err(|e| Error::Invalid(e.to_string()))?;
    let payload: Value = serde_json::from_slice(&bytes)?;
    if object(&payload, "textures payload")?.is_none() {
        return Err(Error::Invalid("textures payload 不能为 null".into()));
    }
    if let Some(id) = id
        && let Some(actual) = text(field(&payload, "profileId"), "profileId")?
        && uuid(actual)? != id
    {
        return Err(Error::Security(
            "textures profileId 与 Mojang 查询 UUID 不匹配".into(),
        ));
    }
    let textures = field(&payload, "textures");
    if textures.is_null() {
        Ok(Profile::default())
    } else {
        parse_textures(textures)
    }
}
pub fn parse_capes(json: &Value) -> Result<Profile> {
    checked(json)?;
    Ok(Profile {
        cape: text(field(json, "cape_url"), "cape_url")?.map(str::to_owned),
        ..Profile::default()
    })
}
pub fn parse_wynntils(json: &Value) -> Result<Profile> {
    checked(json)?;
    let user = field(json, "user");
    object(user, "user")?;
    let cosmetics = field(user, "cosmetics");
    if object(cosmetics, "cosmetics")?.is_none() {
        return Ok(Profile::default());
    }
    let has_cape = gson_flag(field(cosmetics, "hasCape"), "hasCape")?;
    let has_elytra = gson_flag(field(cosmetics, "hasElytra"), "hasElytra")?;
    let Some(encoded) = text(field(cosmetics, "texture"), "texture")? else {
        return Ok(Profile::default());
    };
    let data = format!("data:image/png;base64,{encoded}");
    if has_cape {
        Ok(Profile {
            cape: Some(data),
            ..Profile::default()
        })
    } else if has_elytra {
        Ok(Profile {
            elytra: Some(data),
            ..Profile::default()
        })
    } else {
        Err(Error::Invalid("Wynntils 未声明披风或鞘翅类型".into()))
    }
}
pub fn uuid(text: &str) -> Result<u128> {
    uuid::Uuid::parse_str(text)
        .map(|u| u.as_u128())
        .map_err(|e| crate::error::Error::Invalid(e.to_string()))
}
