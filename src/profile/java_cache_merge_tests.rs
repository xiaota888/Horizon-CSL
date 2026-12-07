// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::{horizon::state::LoadResult, test_suite::tempfile::tempdir};
use std::{fs, sync::{Arc, atomic::AtomicBool}};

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

