// SPDX-License-Identifier: GPL-3.0-only
use super::{DiskProfile, Origin, local};
use crate::{
    config::{Config, Source},
    error::{Error, Result},
    profile::{Model, Profile},
    security::{Policy, Purpose},
};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    player: String,
    record: String,
    sources: [Option<String>; 3],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JavaProfile {
    #[serde(default)]
    skin_url: serde_json::Value,
    #[serde(default)]
    cape_url: serde_json::Value,
    #[serde(default)]
    elytra_url: serde_json::Value,
    #[serde(default)]
    model: serde_json::Value,
}

pub(super) fn export_local(
    root: &Path,
    config: &Config,
    name: &str,
    id: u128,
    profile: &Profile,
) -> Result<Vec<u8>> {
    if id == 0 || name.is_empty() || name.len() > 16
        || !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(Error::Invalid("Java ProfileCache 导出的玩家身份无效".into()));
    }
    let canonical_root = root.canonicalize()?;
    let mut output = serde_json::Map::new();
    for (kind, field, path) in [
        ("skin", "skinUrl", &profile.skin),
        ("cape", "capeUrl", &profile.cape),
        ("elytra", "elytraUrl", &profile.elytra),
    ] {
        let Some(path) = path.as_deref().filter(|_| kind != "cape" || config.enable_cape) else {
            continue;
        };
        let mut sources = config.loadlist.iter().filter(|source| {
            source.enabled()
                && source.api.eq_ignore_ascii_case("Legacy")
                && source.text(kind).is_some_and(|template| {
                    ["{USERNAME}", "{UUID}", "{STANDARD_UUID}"]
                        .iter().any(|placeholder| template.contains(placeholder))
                })
                && matches_local_template(path, source, kind, name, id)
        });
        if sources.next().is_none() || sources.next().is_some() {
            continue;
        }
        if root.join(path).canonicalize().is_ok_and(|file| {
            file.starts_with(&canonical_root) && file.is_file()
        }) {
            output.insert(field.into(), serde_json::Value::String(format!("(LOCAL){path}")));
        }
    }
    if output.is_empty() {
        return Err(Error::Invalid("没有可导出的本地 Java ProfileCache 纹理".into()));
    }
    if output.contains_key("skinUrl") {
        let model = match profile.model {
            Model::Classic => "default",
            Model::Slim => "slim",
            Model::Auto => "auto",
        };
        output.insert("model".into(), serde_json::Value::String(model.into()));
    }
    Ok(serde_json::to_vec(&output)?)
}

pub(super) fn load(
    root: &Path,
    config: &Config,
    policy: &Policy,
    name: &str,
    id: u128,
) -> Result<Option<DiskProfile>> {
    if id == 0
        || name.is_empty()
        || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return Ok(None);
    }
    let binding: Option<Binding> = match local(
        root,
        &format!("ImportJavaProfiles/{id:032x}.json"),
        64 * 1024,
    ) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes)?),
        Err(Error::NotFound) => None,
        Err(error) => return Err(error),
    };
    let bytes = if let Some(binding) = &binding {
        if !binding.player.eq_ignore_ascii_case(name)
            || binding.record.to_ascii_lowercase().starts_with("horizon-")
            || !binding.record.ends_with(".json")
            || binding.record.contains(['/', '\\', ':', '\0'])
        {
            return Err(Error::Invalid(
                "Java ProfileCache 映射的玩家或文件名无效".into(),
            ));
        }
        local(root, &format!("ProfileCache/{}", binding.record), 64 * 1024)?
    } else {
        let file = format!(
            "ProfileCache/GameProfile[id={}, name={name}, properties={{}}].json",
            uuid::Uuid::from_u128(id)
        );
        // saveLocalProfile uses the credential as-is; loadLocalProfile lowercases it.
        let lower = file["ProfileCache/".len()..].to_ascii_lowercase();
        match local(root, &file, 64 * 1024) {
            Ok(bytes) => bytes,
            Err(Error::NotFound) => match local(root, &format!("ProfileCache/{lower}"), 64 * 1024) {
                Ok(bytes) => bytes,
                Err(Error::NotFound) => match older_credential(root, name, id)? {
                    Some(record) => local(root, &format!("ProfileCache/{record}"), 64 * 1024)?,
                    None => return Ok(None),
                },
                Err(error) => return Err(error),
            },
            Err(error) => return Err(error),
        }
    };
    let json = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
    let old: JavaProfile = serde_json::from_slice(json)?;
    let mut profile = Profile {
        model: match old.model.as_str() {
            Some("slim") => Model::Slim,
            Some("auto") => Model::Auto,
            _ => Model::Classic,
        },
        ..Profile::default()
    };
    let mut origins = std::array::from_fn(|_| Origin::default());
    for (i, (entry, key, slot)) in [
        (old.skin_url, "skin", &mut profile.skin),
        (old.cape_url, "cape", &mut profile.cape),
        (old.elytra_url, "elytra", &mut profile.elytra),
    ]
    .into_iter()
    .enumerate()
    {
        let Some(entry) = entry.as_str() else { continue };
        if i == 1 && !config.enable_cape {
            continue;
        }
        let mut matches = config.loadlist.iter().filter_map(|source| {
            if !source.enabled() {
                return None;
            }
            if let Some(binding) = &binding {
                if binding.sources[i].as_deref() != Some(source.name.as_str()) {
                    return None;
                }
                if config.loadlist.iter().filter(|s| s.enabled() && s.name == source.name).take(2).count() != 1 {
                    return None;
                }
            } else if !source.api.eq_ignore_ascii_case("Legacy")
                || !source.text(key).is_some_and(|template| {
                    ["{USERNAME}", "{UUID}", "{STANDARD_UUID}"]
                        .iter().any(|key| template.contains(key))
                })
            {
                // A co-located hash ID or shared path does not establish the source or player.
                return None;
            }
            bind_location_for(entry, source, key, name, Some(id), policy).map(|path| (source, path))
        });
        let Some((source, path)) = matches.next() else { continue };
        if matches.next().is_some() {
            continue;
        }
        *slot = Some(path.to_owned());
        origins[i] = Origin {
            server: false,
            legacy: false,
            remote: path.starts_with("http://") || path.starts_with("https://"),
            agent: source.text("userAgent").map(str::to_owned),
            source: Some(source.fingerprint()),
            profile_proofs: Some(Vec::new()),
        };
    }
    Ok((!profile.empty()).then_some(DiskProfile {
        profile,
        checked_remote_urls: true,
        origins: Some(origins),
    }))
}

/// Authlib 1.5.25 and 6.0.54 use Commons Lang's identity hash prefix.
/// The hash cannot identify the player; require the full UUID/name/empty-property
/// suffix and reject ambiguous files rather than choosing one by timestamp.
fn older_credential(root: &Path, name: &str, id: u128) -> Result<Option<String>> {
    let dir = match root.join("ProfileCache").canonicalize() {
        Ok(dir) => dir,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if !dir.starts_with(root.canonicalize()?) {
        return Ok(None);
    }
    let suffix = format!("id={},name={},properties={{}}", uuid::Uuid::from_u128(id), name.to_ascii_lowercase());
    let mut result = None;
    for (index, file) in std::fs::read_dir(dir)?.enumerate() {
        if index >= 4096 {
            return Ok(None);
        }
        let basename = file?.file_name();
        let Some(basename) = basename.to_str() else { continue };
        let lowered = basename.to_ascii_lowercase();
        let Some((hash, remainder)) = lowered.strip_prefix("com.mojang.authlib.gameprofile@")
            .and_then(|value| value.split_once('[')) else { continue };
        let Some(remainder) = remainder.strip_prefix(&suffix) else { continue };
        if hash.is_empty() || hash.len() > 8 || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            || !matches!(remainder, "].json" | ",legacy=false].json")
        {
            continue;
        }
        if result.is_some() {
            return Ok(None);
        }
        result = Some(basename.to_owned());
    }
    Ok(result)
}

#[cfg(test)]
fn bind_location<'a>(
    entry: &'a str,
    source: &Source,
    slot: &str,
    name: &str,
    policy: &Policy,
) -> Option<&'a str> {
    bind_location_for(entry, source, slot, name, None, policy)
}

fn bind_location_for<'a>(
    entry: &'a str,
    source: &Source,
    slot: &str,
    name: &str,
    id: Option<u128>,
    policy: &Policy,
) -> Option<&'a str> {
    let (path, wrapped_local) = if let Some(value) = entry.strip_prefix("(LOCAL_LEGACY)") {
        let (hash, path) = value.split_once(',')?;
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        (path, true)
    } else if let Some(path) = entry.strip_prefix("(LOCAL)") {
        (path, true)
    } else if let Some(path) = entry.strip_prefix("(LEGACY)") {
        (path, false)
    } else if entry.starts_with("https://") || entry.starts_with("http://") {
        (entry, false)
    } else {
        // Java BASE64 只记录内容哈希，不能证明数据根和来源。
        return None;
    };
    let remote = path.starts_with("https://") || path.starts_with("http://");
    if wrapped_local == remote {
        return None;
    }
    if remote {
        policy.validate(path, Purpose::Provider).ok()?;
    } else if path.contains([':', '\\', '\0']) || Path::new(path).components().any(|part| {
        !matches!(
            part,
            std::path::Component::Normal(_) | std::path::Component::CurDir
        )
    }) {
        return None;
    }
    if source.api.eq_ignore_ascii_case("Legacy") {
        let mut template = source.text(slot)?.replace("{USERNAME}", name);
        if let Some(id) = id {
            template = template.replace("{UUID}", &format!("{id:032x}"))
                .replace("{STANDARD_UUID}", &uuid::Uuid::from_u128(id).to_string());
        }
        return (template == path).then_some(path);
    }
    if ["CustomSkinAPI", "CustomSkinAPIPlus", "UniSkinAPI"]
        .iter()
        .any(|api| source.api.eq_ignore_ascii_case(api))
    {
        let prefix = format!("{}textures/", source.text("root")?);
        let hash = path.strip_prefix(&prefix)?;
        return (!hash.is_empty()
            && hash != "."
            && hash != ".."
            && hash
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')))
        .then_some(path);
    }
    None
}

/// Old Rust slots without a route may be recovered only from a current local
/// Legacy rule or an independently bound local texture store.
pub(super) fn matches_local_template(path: &str, source: &crate::config::Source, kind: &str, name: &str, id: u128) -> bool {
    if crate::security::is_http(path) {
        return false;
    }
    bind_location_for(&format!("(LOCAL){path}"), source, kind, name, Some(id), &Policy::default()).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{horizon::state::LoadResult, profile::resolver::Resolver};
    use std::{
        fs,
        sync::{Arc, atomic::AtomicBool},
    };

    #[test]
    fn older_credentials_and_uuid_templates_require_an_unambiguous_identity() {
        let temp = crate::test_suite::tempfile::tempdir().unwrap();
        let root = temp.path();
        let dir = root.join("ProfileCache");
        fs::create_dir(&dir).unwrap();
        let first = dir.join("com.mojang.authlib.GameProfile@1ba9117e[id=00000000-0000-0000-0000-00000000002a,name=Alice,properties={},legacy=false].json");
        let second = dir.join("com.mojang.authlib.gameprofile@feed[id=00000000-0000-0000-0000-00000000002a,name=alice,properties={}].json");
        let contents = br#"{"skinUrl":"(LOCAL)LocalSkin/0000000000000000000000000000002a.png","capeUrl":"(LOCAL)LocalSkin/00000000-0000-0000-0000-00000000002a.png","elytraUrl":"(LOCAL)LocalSkin/Alice.png"}"#;
        fs::write(&first, contents).unwrap();
        let mut config = Config::parse(r#"{"loadlist":[{"name":"Source","type":"Legacy","skin":"LocalSkin/{UUID}.png","cape":"LocalSkin/{STANDARD_UUID}.png","elytra":"LocalSkin/{USERNAME}.png"}]}"#).unwrap();
        let verify = |config: &Config, name, id| load(root, config, &Policy::for_config(config), name, id).unwrap();
        let decoded = verify(&config, "Alice", 42).unwrap();
        assert!(decoded.profile.full() && decoded.profile.elytra.is_some());
        assert!(verify(&config, "Alice", 43).is_none());
        assert!(verify(&config, "Bob", 42).is_none());
        config.loadlist[0].name = "Renamed".into();
        assert!(verify(&config, "Alice", 42).is_some());
        fs::write(&second, contents).unwrap();
        assert!(verify(&config, "Alice", 42).is_none());
        fs::remove_file(&first).unwrap();
        assert!(verify(&config, "Alice", 42).is_some());
        assert_eq!(fs::read(second).unwrap(), contents);
    }

    #[test]
    fn mapped_java_cache_recovers_independent_local_slots_and_can_retry() {
        let temp = crate::test_suite::tempfile::tempdir().unwrap();
        let root = temp.path();
        for dir in ["ProfileCache", "ImportJavaProfiles", "local/textures"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        fs::write(root.join("local/Alice.json"), b"broken profile").unwrap();
        let java = br#"{"skinUrl":"(LOCAL)local/textures/skin.png","capeUrl":"(LOCAL)local/textures/cape.png","elytraUrl":"(BASE64)abcd","model":"slim"}"#;
        let old = root.join("ProfileCache/GameProfile Alice.json");
        fs::write(&old, java).unwrap();
        let binding = root.join(format!("ImportJavaProfiles/{:032x}.json", 42));
        fs::write(&binding, br#"{"player":"Alice","record":"GameProfile Alice.json","sources":["Site","Site","Site"]}"#).unwrap();
        fs::write(root.join("local/textures/skin.png"), b"invalid image").unwrap();
        let cfg = Config::parse(r#"{"enableLocalProfileCache":true,"loadlist":[{"name":"Site","type":"CustomSkinAPI","root":"local/"}]}"#).unwrap();
        let mut resolver =
            Resolver::new(root.to_owned(), Arc::new(AtomicBool::new(false))).unwrap();
        let empty = Profile::default();
        assert!(matches!(
            resolver.resolve_for_render(&cfg, "Alice", 42, Ok(&empty), None, false),
            LoadResult::ProfileFailure(_)
        ));
        image::RgbaImage::new(64, 32)
            .save(root.join("local/textures/cape.png"))
            .unwrap();
        for pass in 0..3 {
            if pass == 1 {
                image::RgbaImage::new(64, 64)
                    .save(root.join("local/textures/skin.png"))
                    .unwrap();
            }
            let LoadResult::Textures((resolved, rendered)) =
                resolver.resolve_for_render(&cfg, "Alice", 42, Ok(&empty), None, false)
            else {
                panic!("migrated slots");
            };
            assert!(!resolved.authoritative);
            assert_eq!(resolved.profile.model, Model::Slim);
            assert_eq!(rendered.slots[0].is_some(), pass > 0);
            assert!(rendered.slots[1].is_some());
            assert!(rendered.slots[2].is_none());
        }
        assert_eq!(fs::read(old).unwrap(), java);
        assert_eq!(fs::read_dir(root.join("ProfileCache")).unwrap().count(), 1);
        assert!(load(root, &cfg, &Policy::for_config(&cfg), "Bob", 42).is_err());
        assert!(
            load(root, &cfg, &Policy::for_config(&cfg), "Alice", 43)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn remote_bindings_need_an_exact_source_and_cannot_treat_markers_as_urls() {
        let cfg=Config::parse(r#"{"loadlist":[{"name":"Remote","type":"Legacy","skin":"https://example.org/{USERNAME}.png"},{"name":"Local","type":"Legacy","skin":"LocalSkin/{USERNAME}.png"}]}"#).unwrap();
        let policy = Policy::for_config(&cfg);
        let remote = &cfg.loadlist[0];
        assert_eq!(
            bind_location(
                "(LEGACY)https://example.org/Alice.png",
                remote,
                "skin",
                "Alice",
                &policy
            ),
            Some("https://example.org/Alice.png")
        );
        for value in [
            "(LEGACY)https://example.org/Bob.png",
            "(LOCAL)https://example.org/Alice.png",
            "(LEGACY)http://127.0.0.1/Alice.png",
            "(BASE64)fake",
        ] {
            assert!(bind_location(value, remote, "skin", "Alice", &policy).is_none());
        }
        let mut moved = remote.clone();
        moved.options.insert(
            "skin".into(),
            serde_json::json!("https://example.org/moved/{USERNAME}.png"),
        );
        assert!(
            bind_location(
                "(LEGACY)https://example.org/Alice.png",
                &moved,
                "skin",
                "Alice",
                &policy
            )
            .is_none()
        );
        let local = &cfg.loadlist[1];
        assert_eq!(
            bind_location(
                "(LOCAL_LEGACY)0123456789012345678901234567890123456789,LocalSkin/Alice.png",
                local,
                "skin",
                "Alice",
                &policy
            ),
            Some("LocalSkin/Alice.png")
        );
        assert!(
            bind_location(
                "(LOCAL)../LocalSkin/Alice.png",
                local,
                "skin",
                "Alice",
                &policy
            )
            .is_none()
        );
    }
}
