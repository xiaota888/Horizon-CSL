// SPDX-License-Identifier: GPL-3.0-only
use crate::error::{Error, Result};
use serde_json::Value;
use std::borrow::Cow;
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Model {
    #[default]
    Classic,
    Slim,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Profile {
    pub skin: Option<String>,
    pub cape: Option<String>,
    pub elytra: Option<String>,
    pub model: Model,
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
