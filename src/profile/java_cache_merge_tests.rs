// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::{horizon::state::LoadResult, test_suite::tempfile::tempdir};
use std::{fs, sync::{Arc, atomic::AtomicBool}};

#[test]
fn mapped_java_remote_record_checks_credential_identity_and_current_source() {
    let instance = tempdir().unwrap();
    let root = instance.path();
    let cache = root.join("ProfileCache");
    let imports = root.join("ImportJavaProfiles");
    fs::create_dir(&cache).unwrap();
    fs::create_dir(&imports).unwrap();

    let mapping = imports.join("0000000000000000000000000000002a.json");
    // Authlib 10.0.77 record format with a synthetic, opaque property.
    let valid = "gameprofile[id=00000000-0000-0000-0000-00000000002a, name=alice, properties={textures=[property[name=textures, value=ymvua2g=, signature=zxhhbxbszq==]]}].json";
    let payload = br#"{"skinUrl":"https://skin.example.com/textures/abc123","capeUrl":"https://other.example.com/textures/direct","model":"slim"}"#;
    let cfg = Config::parse(r#"{"loadlist":[{"name":"Known","type":"CustomSkinAPI","root":"https://skin.example.com/"}]}"#).unwrap();
    let policy = Policy::for_config(&cfg);

    let write_mapping = |record: &str, source: &str| {
        let binding = serde_json::json!({
            "player": "Alice",
            "record": record,
            "sources": [source, source, null],
        });
        fs::write(&mapping, serde_json::to_vec(&binding).unwrap()).unwrap();
    };
    let read = || java_cache::load(root, &cfg, &policy, "Alice", 42);

    fs::write(cache.join(valid), payload).unwrap();
    assert!(read().unwrap().is_none());
    write_mapping(valid, "Known");
    let imported = read().unwrap().unwrap();
    assert_eq!(imported.profile.skin.as_deref(), Some("https://skin.example.com/textures/abc123"));
    assert!(imported.profile.cape.is_none());
    assert_eq!(imported.profile.model, Model::Slim);
    let origin = &imported.origins.as_ref().unwrap()[0];
    assert!(origin.remote);
    assert_eq!(origin.source, Some(cfg.loadlist[0].fingerprint()));
    assert!(origin.profile_proofs.as_ref().unwrap().is_empty());
    write_mapping(valid, "Unknown");
    assert!(read().unwrap().is_none());

    for other in [
        valid.replace("00000000002a", "00000000002b"),
        valid.replace("name=alice", "name=bob"),
        valid.replace("id=00000000", "id=invalid!"),
        "com.mojang.authlib.GameProfile@feed[id=00000000-0000-0000-0000-00000000002b,name=Alice,properties={},legacy=false].json".to_owned(),
    ] {
        fs::write(cache.join(&other), payload).unwrap();
        write_mapping(&other, "Known");
        assert!(matches!(read(), Err(Error::Invalid(_))), "{other}");
        assert_eq!(fs::read(cache.join(&other)).unwrap(), payload);
    }
    assert_eq!(fs::read(cache.join(valid)).unwrap(), payload);
}

#[test]
fn java_cache_null_is_missing_and_keeps_import_priority() {
    let instance = tempdir().unwrap();
    let root = instance.path();
    let cache = root.join("ProfileCache");
    let imports = root.join("ImportJavaProfiles");
    fs::create_dir(&cache).unwrap();
    fs::create_dir(&imports).unwrap();
    let preferred = cache.join("gameprofile[id=00000000-0000-0000-0000-00000000002a, name=alice, properties={}].json");
    let older = cache.join("com.mojang.authlib.GameProfile@feed[id=00000000-0000-0000-0000-00000000002a,name=Alice,properties={}].json");
    let other_identity = cache.join("com.mojang.authlib.GameProfile@feed[id=00000000-0000-0000-0000-00000000002b,name=Alice,properties={}].json");
    let alias = cache.join("gameprofile.json");
    let valid = br#"{"skinUrl":"(LOCAL)LocalSkin/Alice.png","model":"slim"}"#;
    let null = b"\xef\xbb\xbf \r\nnull\t";
    let cfg = Config::parse(
        r#"{"loadlist":[{"name":"Local","type":"Legacy","skin":"LocalSkin/{USERNAME}.png"}]}"#,
    )
    .unwrap();
    let policy = Policy::for_config(&cfg);
    let read = || java_cache::load(root, &cfg, &policy, "Alice", 42);

    fs::write(&preferred, null).unwrap();
    fs::write(&other_identity, valid).unwrap();
    assert!(matches!(read(), Ok(None)));
    fs::write(&older, valid).unwrap();
    assert_eq!(read().unwrap().unwrap().profile.model, Model::Slim);
    assert_eq!(fs::read(&preferred).unwrap(), null);

    fs::write(
        imports.join("0000000000000000000000000000002a.json"),
        br#"{"player":"Alice","record":"gameprofile.json","sources":["Local",null,null]}"#,
    )
    .unwrap();
    fs::write(&alias, valid).unwrap();
    assert_eq!(read().unwrap().unwrap().profile.model, Model::Slim);
    fs::write(&alias, b"null").unwrap();
    assert!(matches!(read(), Ok(None)));
    assert_eq!(fs::read(&alias).unwrap(), b"null");
    assert_eq!(fs::read(&older).unwrap(), valid);
    assert_eq!(fs::read(&other_identity).unwrap(), valid);
}

#[test]
fn java_cache_recovers_corrupt_preferred_record_without_rewriting_or_relaxing_identity() {
    let instance = tempdir().unwrap();
    let root = instance.path();
    let cache = root.join("ProfileCache");
    fs::create_dir(&cache).unwrap();
    let lower = cache.join("gameprofile[id=00000000-0000-0000-0000-00000000002a, name=alice, properties={}].json");
    let older = cache.join("com.mojang.authlib.GameProfile@feed[id=00000000-0000-0000-0000-00000000002a,name=Alice,properties={}].json");
    let valid = br#"{"skinUrl":"(LOCAL)LocalSkin/Alice.png","model":"slim"}"#;
    fs::write(&lower, b"broken").unwrap();
    fs::write(&older, valid).unwrap();
    let cfg = Config::parse(r#"{"loadlist":[{"type":"Legacy","skin":"LocalSkin/{USERNAME}.png"}]}"#).unwrap();
    let policy = Policy::for_config(&cfg);

    let restored = java_cache::load(root, &cfg, &policy, "Alice", 42).unwrap().unwrap();
    assert_eq!(restored.profile.model, Model::Slim);
    assert!(java_cache::load(root, &cfg, &policy, "Bob", 42).unwrap().is_none());
    assert!(java_cache::load(root, &cfg, &policy, "Alice", 43).unwrap().is_none());
    assert_eq!(fs::read(&lower).unwrap(), b"broken");
    assert_eq!(fs::read(&older).unwrap(), valid);

    fs::write(&lower, br#"{"skinUrl":"(LOCAL)LocalSkin/Alice.png","model":"default"}"#).unwrap();
    let restored = java_cache::load(root, &cfg, &policy, "Alice", 42).unwrap().unwrap();
    assert_eq!(restored.profile.model, Model::Classic);
    fs::write(&lower, br#"{"skinUrl":"https://example.invalid/Alice.png"}"#).unwrap();
    assert!(java_cache::load(root, &cfg, &policy, "Alice", 42).unwrap().is_none());
}

#[test]
fn second_phase_java_export_checks_current_local_sources() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("LocalSkin")).unwrap();
    fs::write(root.join("LocalSkin/Alice.png"), b"local fixture").unwrap();
    let config = Config::parse(r#"{"loadlist":[{"type":"Legacy","skin":"LocalSkin/{USERNAME}.png"}]}"#).unwrap();
    let resolver = Resolver::new(root.into(), Arc::new(AtomicBool::new(false))).unwrap();
    let profile = Profile {
        skin: Some("LocalSkin/Alice.png".into()),
        cape: Some("https://example.invalid/cape.png".into()),
        model: Model::Slim,
        ..Profile::default()
    };
    let exported = resolver.export_java_local_profile(&config, "Alice", 42, &profile).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&exported).unwrap();
    assert_eq!(json, serde_json::json!({"skinUrl":"(LOCAL)LocalSkin/Alice.png","model":"slim"}));
    assert!(resolver.export_java_local_profile(&config, "Bob", 42, &profile).is_err());
    assert!(resolver.export_java_local_profile(&config, "Alice", 0, &profile).is_err());
    let record = root.join("ProfileCache/gameprofile[id=00000000-0000-0000-0000-00000000002a, name=alice, properties={}].json");
    fs::create_dir(record.parent().unwrap()).unwrap();
    fs::write(&record, &exported).unwrap();
    let policy = Policy::for_config(&config);
    let restored = java_cache::load(root, &config, &policy, "Alice", 42).unwrap().unwrap();
    assert_eq!(restored.profile.skin, profile.skin);
    assert!(restored.profile.cape.is_none());
    assert_eq!(restored.profile.model, Model::Slim);
    assert_eq!(fs::read(&record).unwrap(), exported);
    if let Some(path) = std::env::var_os("HORIZON_CSL_SECOND_PHASE_EVIDENCE") {
        fs::write(std::path::PathBuf::from(path).join("java-profile-export.json"), &exported).unwrap();
    }
}

#[test]
fn opt_in_java_writeback_uses_verified_local_slots_and_preserves_prior_cache() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("LocalSkin")).unwrap();
    let local_skin = root.join("LocalSkin/Alice.png");
    image::RgbaImage::from_pixel(64, 64, image::Rgba([51, 60, 70, 255]))
        .save(&local_skin).unwrap();
    let base = r#"{"enableLocalProfileCache":true,"cacheExpiry":0,"loadlist":[
        {"name":"Assets","type":"Legacy","skin":"LocalSkin/{USERNAME}.png"}
    ]}"#;
    let mut settings: serde_json::Value = serde_json::from_str(base).unwrap();
    let (player, id) = ("Alice", 42);
    let record = root.join("ProfileCache/gameprofile[id=00000000-0000-0000-0000-00000000002a, name=alice, properties={}].json");
    let run = |settings: &serde_json::Value| {
        let cfg = Config::parse(&settings.to_string()).unwrap();
        let mut resolver = Resolver::new(root.into(), Arc::new(AtomicBool::new(false))).unwrap();
        resolver.resolve_for_render(&cfg, player, id, Ok(&Profile::default()), None, false)
    };
    assert!(matches!(run(&settings), LoadResult::Textures(_)));
    assert!(!record.exists());
    settings["horizonWriteJavaLocalProfileCache"] = serde_json::Value::Bool(true);
    settings["forceDisableCache"] = serde_json::Value::Bool(true);
    assert!(matches!(run(&settings), LoadResult::Textures(_)));
    assert!(!record.exists());
    settings["forceDisableCache"] = serde_json::Value::Bool(false);
    fs::write(&local_skin, b"invalid PNG").unwrap();
    let _ = run(&settings);
    assert!(!record.exists());
    image::RgbaImage::from_pixel(64, 64, image::Rgba([51, 60, 70, 255]))
        .save(&local_skin).unwrap();
    assert!(matches!(run(&settings), LoadResult::Textures(_)));
    let written = fs::read(&record).unwrap();
    let stored: serde_json::Value = serde_json::from_slice(&written).unwrap();
    assert_eq!(stored["skinUrl"], "(LOCAL)LocalSkin/Alice.png");
    let cfg = Config::parse(&settings.to_string()).unwrap();
    let imported = java_cache::load(root, &cfg, &Policy::for_config(&cfg), player, id)
        .unwrap().unwrap();
    assert_eq!(imported.profile.skin.as_deref(), Some("LocalSkin/Alice.png"));
    fs::write(&record, b"Java owned").unwrap();
    assert!(matches!(run(&settings), LoadResult::Textures(_)));
    assert_eq!(fs::read(&record).unwrap(), b"Java owned");
    if let Some(path) = std::env::var_os("HORIZON_CSL_CACHE_WRITEBACK_EVIDENCE") {
        fs::write(std::path::PathBuf::from(path).join(record.file_name().unwrap()), written).unwrap();
    }
}

#[test]
fn java_writeback_rejects_a_replacement_source_with_the_same_texture_path() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    fs::create_dir(root.join("LocalSkin")).unwrap();
    fs::write(root.join("LocalSkin/Alice.png"), b"local fixture").unwrap();
    let previous = Config::parse(
        r#"{"loadlist":[{"name":"Original","type":"Legacy","skin":"LocalSkin/{USERNAME}.png"}]}"#,
    )
    .unwrap();
    let current = Config::parse(
        r#"{"loadlist":[{"name":"Replacement","type":"Legacy","skin":"LocalSkin/{USERNAME}.png"}]}"#,
    )
    .unwrap();
    let mut origins = std::array::from_fn(|_| Origin::default());
    origins[0] = Origin {
        legacy: true,
        source: Some(previous.loadlist[0].fingerprint()),
        profile_proofs: Some(Vec::new()),
        ..Origin::default()
    };
    let snapshot = DiskProfile {
        profile: Profile { skin: Some("LocalSkin/Alice.png".into()), ..Profile::default() },
        checked_remote_urls: true,
        origins: Some(origins),
    };
    assert!(java_cache::export_local(root, &current, "Alice", 42, &snapshot.profile).is_ok());
    // 目录故意不创建，只有试图发布时才会因找不到目录而失败。
    java_cache::write_local(root, &current, "Alice", 42, &snapshot).unwrap();
    assert!(!root.join("ProfileCache").exists());
}

#[test]
fn java_slots_fill_both_live_and_rust_disk_without_persisting_java_values() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    fs::create_dir_all(root.join("ProfileCache")).unwrap();
    fs::create_dir_all(root.join("LocalSkin")).unwrap();
    fs::create_dir_all(root.join("provider/textures")).unwrap();
    let config = Config::parse(r#"{"enableLocalProfileCache":true,"loadlist":[
        {"name":"primary","type":"CustomSkinAPI","root":"provider/"},
        {"name":"Legacy assets","type":"Legacy","cape":"LocalSkin/{USERNAME}-cape.png",
        "elytra":"LocalSkin/{USERNAME}-elytra.png"}
    ]}"#).unwrap();
    let live = root.join("provider/Alice.json");
    let record = root.join("ProfileCache/GameProfile[id=00000000-0000-0000-0000-00000000002a, name=Alice, properties={}].json");
    fs::write(&live, br#"{"skins":{"slim":"online"}}"#).unwrap();
    image::RgbaImage::new(64,64).save(root.join("provider/textures/online.png")).unwrap();
    fs::rename(root.join("provider/textures/online.png"),root.join("provider/textures/online")).unwrap();
    let old = br#"{"skinUrl":{"invalid":true},"capeUrl":"(LOCAL)LocalSkin/Alice-cape.png","elytraUrl":"(LOCAL)LocalSkin/Alice-elytra.png","model":"default"}"#;
    fs::write(&record, old).unwrap();
    let cape = root.join("LocalSkin/Alice-cape.png");
    let wing = root.join("LocalSkin/Alice-elytra.png");
    image::RgbaImage::new(64,32).save(&cape).unwrap();
    fs::write(&wing,b"invalid png").unwrap();
    let resolver = || Resolver::new(root.into(),Arc::new(AtomicBool::new(false))).unwrap();
    // The online source puts a Skin in the Rust cache. The Legacy fixture is masked
    // by its checkPNG-independent load error for Elytra. The isolated loader below
    // exercises whether automatic binding admits only the two known slots.

    let empty = Profile::default();
    let policy = Policy::for_config(&config);
    let migrated = java_cache::load(root,&config,&policy,"Alice",42).unwrap().expect("auto credential");
    assert!(migrated.profile.skin.is_none());
    assert_eq!(migrated.profile.cape.as_deref(), Some("LocalSkin/Alice-cape.png"));
    assert_eq!(migrated.profile.elytra.as_deref(), Some("LocalSkin/Alice-elytra.png"));
    assert!(java_cache::load(root,&config,&policy,"Bob",42).unwrap().is_none());
    assert!(java_cache::load(root,&config,&policy,"Alice",43).unwrap().is_none());

    // Explicit mapping also supports hash-based local URLs. Keep the usual user
    // record format so no source can recover the Java Cape during live resolution.
    fs::create_dir_all(root.join("ImportJavaProfiles")).unwrap();
    let binding = root.join("ImportJavaProfiles/0000000000000000000000000000002a.json");
    fs::write(&binding, br#"{"player":"Alice","record":"legacy.json","sources":[null,"primary","primary"]}"#).unwrap();
    let legacy = root.join("ProfileCache/legacy.json");
    let old_explicit = br#"{"skinUrl":{"invalid":true},"capeUrl":"(LOCAL)provider/textures/javaCape","elytraUrl":"(LOCAL)provider/textures/javaWing","model":"default"}"#;
    fs::write(&legacy, old_explicit).unwrap();
    fs::copy(&cape, root.join("provider/textures/javaCape")).unwrap();
    fs::copy(&wing, root.join("provider/textures/javaWing")).unwrap();
    let mut config = config;
    config.loadlist.truncate(1);
    let mut worker = resolver();
    let LoadResult::Textures((live_profile, rendered)) = worker.resolve_for_render(&config,"Alice",42,Ok(&empty),None,false) else {panic!("live skin")};
    assert_eq!(live_profile.profile.model,Model::Slim);
    assert!(rendered.slots[0].is_some() && rendered.slots[1].is_some() && rendered.slots[2].is_none());
    assert!(!live_profile.authoritative);
    fs::copy(&cape, root.join("provider/textures/javaWing")).unwrap();
    let LoadResult::Textures((_, rendered)) = worker.resolve_for_render(&config,"Alice",42,Ok(&empty),None,false) else {panic!("memory hit")};
    assert!(rendered.slots.iter().all(Option::is_some));
    fs::write(&live,b"invalid JSON").unwrap();
    let LoadResult::Textures((disk_profile, rendered)) = resolver().resolve_for_render(&config,"Alice",42,Ok(&empty),None,false) else {panic!("disk hit")};
    assert_eq!(disk_profile.profile.model,Model::Slim);
    assert!(rendered.slots.iter().all(Option::is_some));
    let files: Vec<_> = fs::read_dir(root.join("ProfileCache")).unwrap().map(|f| f.unwrap().path()).collect();
    assert_eq!(files.len(),3);
    let rust = files.iter().find(|p| p.file_name().unwrap().to_string_lossy().starts_with("horizon-")).unwrap();
    let bytes = fs::read_to_string(rust).unwrap();
    assert!(!bytes.contains("javaCape") && !bytes.contains("javaWing"));
    assert_eq!(fs::read(record).unwrap(), old);
    assert_eq!(fs::read(legacy).unwrap(), old_explicit);
}

#[test]
fn each_java_slot_is_independent_and_requires_the_current_explicit_source() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    for dir in ["ProfileCache", "ImportJavaProfiles", "provider/textures"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    let record = root.join("ProfileCache/gameprofile.json");
    fs::write(
        root.join("ImportJavaProfiles/0000000000000000000000000000002a.json"),
        br#"{"player":"Alice","record":"gameprofile.json","sources":["Known","Known","Known"]}"#,
    )
    .unwrap();
    let config = Config::parse(
        r#"{"enableLocalProfileCache":true,"loadlist":[{"name":"Known","type":"CustomSkinAPI","root":"provider/"}]}"#,
    )
    .unwrap();
    let mut worker = Resolver::new(root.into(), Arc::new(AtomicBool::new(false))).unwrap();
    let empty = Profile::default();
    for (index, key) in ["skinUrl", "capeUrl", "elytraUrl"].into_iter().enumerate() {
        let texture = format!("provider/textures/{index}.png");
        image::RgbaImage::new(64, if index == 0 { 64 } else { 32 })
            .save(root.join(&texture))
            .unwrap();
        let old = serde_json::json!({key: format!("(LOCAL){texture}")}).to_string();
        fs::write(&record, &old).unwrap();
        let LoadResult::Textures((resolved, rendered)) =
            worker.resolve_for_render(&config, "Alice", 42, Ok(&empty), None, false)
        else {
            panic!("expected migrated {key}");
        };
        assert!(!resolved.authoritative);
        for (slot, pixels) in rendered.slots.iter().enumerate() {
            assert_eq!(pixels.is_some(), slot == index);
        }
        let mut changed = config.clone();
        changed.loadlist[0].name = "Renamed".into();
        assert!(matches!(
            worker.resolve_for_render(&changed, "Alice", 42, Ok(&empty), None, false),
            LoadResult::NoTextures
        ));
        assert_eq!(fs::read_to_string(&record).unwrap(), old);
    }
}

#[test]
fn post_preview_java_utf8_bom_profile_preserves_identity_and_source_checks() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("ProfileCache")).unwrap();
    let record = root.join("ProfileCache/GameProfile[id=00000000-0000-0000-0000-00000000002a, name=Alice, properties={}].json");
    let text = "\u{feff}{\"skinUrl\":\"(LOCAL)LocalSkin/Alice.png\",\"capeUrl\":\"(LOCAL)LocalSkin/Bob.png\",\"model\":\"slim\"}";
    fs::write(&record, text).unwrap();
    let cfg = Config::parse(r#"{"enableLocalProfileCache":true,"loadlist":[{"name":"Local","type":"Legacy","skin":"LocalSkin/{USERNAME}.png","cape":"LocalSkin/{USERNAME}.png"}]}"#).unwrap();
    let policy = Policy::for_config(&cfg);
    let imported = java_cache::load(root,&cfg,&policy,"Alice",42).unwrap().unwrap();
    assert_eq!(imported.profile.skin.as_deref(), Some("LocalSkin/Alice.png"));
    assert_eq!(imported.profile.model, Model::Slim);
    assert!(imported.profile.cape.is_none());
    assert!(java_cache::load(root,&cfg,&policy,"Alice",43).unwrap().is_none());
    assert_eq!(fs::read(record).unwrap(), text.as_bytes());
}

