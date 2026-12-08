use super::tempfile;
use horizon_csl::config::{Config, ConfigStore};
use serde_json::json;

#[test]
fn compat9_typeless_sites_preserve_neighbors_and_original_config() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("CustomSkinLoader.json");
    let bytes = br#"{"loadlist":[{"name":"Orphan","note":"keep"},{"type":null,"tag":42},{"name":"LocalSkin","type":null}]}"#;
    std::fs::write(&path, bytes).unwrap();
    let store = ConfigStore::open(dir.path()).unwrap();
    let list = &store.current().loadlist;
    assert_eq!(list.len(), 3);
    assert!(!list[0].enabled());
    assert!(!list[1].enabled());
    assert_eq!(list[2].api, "Legacy");
    assert_eq!(list[0].text("note"), Some("keep"));
    assert_eq!(std::fs::read(path).unwrap(), bytes);
}

#[test]
fn compat8_existing_config_without_sources_stays_empty() {
    assert!(
        Config::parse(r#"{"cacheExpiry":10}"#)
            .unwrap()
            .loadlist
            .is_empty()
    );
    assert_eq!(Config::default().loadlist.len(), 11);
}

#[test]
fn compat8_named_defaults_and_unnamed_sources_preserve_user_choices() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("CustomSkinLoader.json");
    let bytes = br#"{"loadlist":[{"name":"LocalSkin","skin":"my/{USERNAME}.png"},{"type":"CustomSkinAPI","root":"mine/"},{"name":"LittleSkin","type":"Legacy","cape":"custom.png"}]}"#;
    std::fs::write(&file, bytes).unwrap();
    let store = ConfigStore::open(dir.path()).unwrap();
    let list = &store.current().loadlist;
    assert_eq!(list.len(), 3);
    assert_eq!(list[0].api, "Legacy");
    assert_eq!(list[0].text("skin"), Some("my/{USERNAME}.png"));
    assert_eq!(list[0].text("cape"), Some("LocalSkin/capes/{USERNAME}.png"));
    assert_eq!(list[1].text("root"), Some("mine/"));
    assert_eq!(list[2].api, "Legacy");
    assert_eq!(list[2].text("root"), None);
    assert_eq!(std::fs::read(file).unwrap(), bytes);
}

#[test]
fn compat8_legacy_extra_paths_are_case_sensitive() {
    let mut c = Config::parse(r#"{"loadlist":[]}"#).unwrap();
    for skin in ["Icons/A.png", "icons/a.png"] {
        let extra = json!({"type":"Legacy","skin": skin}).to_string();
        assert!(c.import_extra(&extra).unwrap());
        assert!(!c.import_extra(&extra).unwrap());
    }
}

#[test]
fn stage1_java_config_import_preserves_explicit_user_choices() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("CustomSkinLoader.json");
    let default = ConfigStore::open(dir.path()).unwrap();
    assert_eq!(default.current().loadlist.len(), 11);
    assert_eq!(default.current().loadlist[7].text("model"), Some("auto"));
    for list in ["[]", "null", "[null]"] {
        assert!(
            Config::parse(&format!("{{\"loadlist\":{list}}}"))
                .unwrap()
                .loadlist
                .is_empty()
        );
    }
    let bytes = br#"{"loadlist":[
        {"name":"LittleSkin","type":"CustomSkinAPI","root":"https://example.org/Custom/","enabled":false},
        {"name":"LocalSkin","type":null,"skin":"my/{USERNAME}.png","cape":null},
        {"name":"Mojang","type":"Legacy","cape":"override.png"},
        {"name":"BlessingSkin","type":"CustomSkinAPI"}
    ],"custom":{"persist":true}}"#;
    std::fs::write(&path, bytes).unwrap();
    let store = ConfigStore::open(dir.path()).unwrap();
    let list = &store.current().loadlist;
    assert_eq!(list.len(), 4);
    assert!(!list[0].enabled());
    assert_eq!(list[0].text("root"), Some("https://example.org/Custom/"));
    assert_eq!(list[1].api, "Legacy");
    assert_eq!(list[1].text("skin"), Some("my/{USERNAME}.png"));
    assert!(list[1].options["cape"].is_null());
    assert_eq!(
        list[1].text("elytra"),
        Some("LocalSkin/elytras/{USERNAME}.png")
    );
    assert_eq!(list[2].api, "Legacy");
    assert_eq!(list[2].text("root"), None);
    assert_eq!(list[3].text("root"), Some("https://skin.prinzeugen.net/"));
    assert_eq!(std::fs::read(path).unwrap(), bytes);
}

#[test]
fn stage1_extralist_retries_failed_save_preserves_sources_and_restarts_idempotently() {
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let mut store = ConfigStore::open(dir.path()).unwrap();
    let main = dir.path().join("CustomSkinLoader.json");
    let old = fs::read(&main).unwrap();
    let extra = dir.path().join("ExtraList");
    let first = br#"{"name":"A","type":"Legacy","skin":"Decor/A.png"}"#;
    let files: &[(&str, &[u8])] = &[
        ("01.json", first),
        (
            "02.TXT",
            br#"{"name":"B","type":"Legacy","skin":"decor/a.png"}"#,
        ),
        ("03.json", first),
        ("04.json", b"{broken"),
    ];
    for (name, bytes) in files {
        fs::write(extra.join(name), bytes).unwrap();
    }
    let blocker = dir.path().join("CustomSkinLoader.json.new");
    fs::create_dir(&blocker).unwrap();
    assert!(store.import_directory().is_err());
    assert_eq!(fs::read(&main).unwrap(), old);
    assert_eq!(store.current().loadlist.len(), 11);
    for (name, bytes) in files {
        assert_eq!(fs::read(extra.join(name)).unwrap(), *bytes);
    }
    fs::remove_dir(&blocker).unwrap();
    store.import_directory().unwrap();
    let names: Vec<_> = store
        .current()
        .loadlist
        .iter()
        .map(|source| source.name.as_str())
        .collect();
    // The duplicate endpoint has one survivor; unaffected sources keep file order.
    assert_eq!(&names[..2], &["B", "A"]);
    assert_eq!(names[2], "GameProfile");
    assert_eq!(names.len(), 13);
    for (name, bytes) in &files[..3] {
        assert_eq!(
            fs::read(extra.join(format!("{name}.imported"))).unwrap(),
            *bytes
        );
    }
    assert_eq!(fs::read(extra.join("04.json")).unwrap(), b"{broken");
    let success = fs::read(&main).unwrap();
    let mut restarted = ConfigStore::open(dir.path()).unwrap();
    restarted.import_directory().unwrap();
    assert_eq!(restarted.current().loadlist.len(), 13);
    assert_eq!(fs::read(main).unwrap(), success);
    println!(
        "ExtraList save failure preserved 4 inputs; retry selected {names:?}; restart idempotent"
    );
}

#[test]
fn java_fields_and_unknown_source_options_survive_round_trip() {
    let input = json!({"version":"14.30","buildNumber":42,"cacheExpiry":7,
        "futureFlag":{"nested":true},"loadlist":[{"name":"Mine","type":"CustomSkinAPI",
        "root":"https://example.org/csl/","tokenOption":"keep","enabled":false}]});
    let config = Config::parse(&input.to_string()).unwrap();
    let output = serde_json::to_value(config).unwrap();
    assert_eq!(output["futureFlag"], input["futureFlag"]);
    assert_eq!(output["loadlist"], input["loadlist"]);
    assert_eq!(output["version"], "14.30");
    assert_eq!(output["cacheExpiry"], 7);
    assert_eq!(output["enableTransparentSkin"], true);
}

#[test]
fn stable_source_order_includes_server_game_profile() {
    let config = Config::default();
    let names: Vec<_> = config.loadlist.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "GameProfile",
            "Mojang",
            "LittleSkin",
            "BlessingSkin",
            "ElyBy",
            "TLauncher",
            "GlitchlessGames",
            "LocalSkin",
            "MinecraftCapes",
            "OptiFine",
            "CloakPlus"
        ]
    );
    assert!(
        !serde_json::to_string(&config)
            .unwrap()
            .contains("cloudskin.top")
    );
    assert_eq!(
        config.loadlist[10].options["cape"],
        "http://161.35.130.99/capes/{USERNAME}.png"
    );
}

#[test]
fn broken_reload_keeps_last_valid_config_and_original_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = ConfigStore::open(dir.path()).unwrap();
    let path = dir.path().join("CustomSkinLoader.json");
    std::fs::write(&path, br#"{"cacheExpiry":77,"loadlist":[]}"#).unwrap();
    store.reload().unwrap();
    std::fs::write(&path, b"{broken").unwrap();
    assert!(store.reload().is_err());
    assert_eq!(store.current().cache_expiry, 77);
    assert_eq!(std::fs::read(&path).unwrap(), b"{broken");
    let backups: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().contains(".broken-"))
        .collect();
    assert_eq!(backups.len(), 1);
    assert_eq!(std::fs::read(backups[0].path()).unwrap(), b"{broken");
}

#[test]
fn txt_extra_list_is_json_and_import_is_deduplicated_without_overwrite() {
    let mut config = Config::default();
    let extra = r#"{"name":"Manual","type":"CustomSkinAPI","root":"https://example.org/csl/"}"#;
    assert!(config.import_extra(extra).unwrap());
    assert!(!config.import_extra(extra).unwrap());
    assert_eq!(config.loadlist[0].name, "Manual");
    assert_eq!(config.loadlist[1].name, "GameProfile");
    assert!(
        config
            .import_extra(r#"{"name":"bad","type":"InventedAPI"}"#)
            .is_err()
    );
    assert!(
        config
            .import_extra(r#"{"name":"bad","type":"CustomSkinAPI"}"#)
            .is_err()
    );
}

#[test]
fn invalid_limits_fail_and_custom_list_is_never_replaced() {
    assert!(Config::parse(r#"{"threadPoolSize":999999}"#).is_err());
    assert!(Config::parse(r#"{"cacheExpiry":-1}"#).is_err());
    let config = Config::parse(r#"{"loadlist":[]}"#).unwrap();
    assert!(config.loadlist.is_empty());
}

#[test]
fn corrupt_startup_recovers_backup_without_replacing_user_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("CustomSkinLoader.json.backup-1"),
        br#"{"cacheExpiry":91,"loadlist":[],"future":true}"#,
    )
    .unwrap();
    std::fs::write(dir.path().join("CustomSkinLoader.json"), b"broken").unwrap();
    let store = ConfigStore::open(dir.path()).unwrap();
    assert_eq!(store.current().cache_expiry, 91);
    assert_eq!(
        std::fs::read(dir.path().join("CustomSkinLoader.json")).unwrap(),
        b"broken"
    );
    let recovery = Config::parse(
        &std::fs::read_to_string(dir.path().join("CustomSkinLoader.recovery.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(recovery.unknown["future"], true);
}
#[test]
fn compat10_gson_scalars_default_null_and_strict_security_values() {
    let config = Config::parse(
        r#"{"threadPoolSize":"9.0","cacheExpiry":31.0,"enableCape":"FaLsE","enableTransparentSkin":null,"version":15.1,"loadlist":[{"name":307,"type":"Legacy","model":false,"checkPNG":"TrUe","skin":"skins/{USERNAME}.png"}]}"#,
    )
    .unwrap();
    assert_eq!(config.thread_pool_size, 9);
    assert_eq!(config.cache_expiry, 31);
    assert!(!config.enable_cape);
    assert!(config.enable_transparent_skin);
    assert_eq!(config.version, "15.1");
    assert_eq!(config.loadlist[0].name, "307");
    assert_eq!(config.loadlist[0].text("model"), Some("false"));
    assert_eq!(config.loadlist[0].options["checkPNG"], true);
    for invalid in [
        r#"{"cacheExpiry":"30.5"}"#,
        r#"{"threadPoolSize":true}"#,
        r#"{"loadlist":[{"type":"Legacy","skin":true}]}"#,
        r#"{"loadlist":[{"type":"Legacy","userAgent":[]}]}"#,
        r#"{"loadlist":[{"type":"Legacy","userAgent":{}}]}"#,
        r#"{"horizonSecurity":{"trustedHosts":[{"host":"example.org","allowPrivate":"true"}]}}"#,
    ] {
        assert!(Config::parse(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn java_user_agent_scalar_is_accepted_in_config_and_extra_list() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("CustomSkinLoader.json");
    let bytes = br#"{"loadlist":[
        {"name":"Configured","type":"Legacy","skin":"skins/{USERNAME}.png","userAgent":151}
    ]}"#;
    std::fs::write(&path, bytes).unwrap();
    let mut store = ConfigStore::open(dir.path()).unwrap();
    let configured = &store.current().loadlist[0];
    assert_eq!(configured.name, "Configured");
    assert_eq!(configured.text("userAgent"), Some("151"));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);

    let extra = dir.path().join("ExtraList/agent.json");
    std::fs::write(
        extra,
        br#"{"name":"Imported","type":"Legacy","skin":"other/{USERNAME}.png","userAgent":false}"#,
    )
    .unwrap();
    assert!(store.import_directory().unwrap().is_empty());
    let reopened = ConfigStore::open(dir.path()).unwrap();
    let list = &reopened.current().loadlist;
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].name, "Imported");
    assert_eq!(list[0].text("userAgent"), Some("false"));
    assert_eq!(list[1].text("userAgent"), Some("151"));
}

#[test]
fn compat10_custom_directories_follow_known_loaders_and_extralist() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("CustomSkinLoader.json");
    let config = br#"{"loadlist":[{"type":"Legacy","skin":"./manual/{USERNAME}/skin.png","cape":"https://example.org/not-local.png"},{"type":"CustomSkinAPI","root":"./custom/profiles/"},{"type":"WynntilsAPI","root":"./guild/profiles/fixture.json"}]}"#;
    std::fs::write(&path, config).unwrap();
    let mut store = ConfigStore::open(d.path()).unwrap();
    for expected in ["manual/init", "custom/profiles", "guild/profiles"] {
        assert!(d.path().join(expected).is_dir(), "{expected}");
    }
    assert!(!d.path().join("guild/profiles/fixture.json").exists());
    assert_eq!(std::fs::read(&path).unwrap(), config);
    std::fs::write(
        d.path().join("ExtraList/site.json"),
        br#"{"type":"UniSkinAPI","root":"./extra/profiles/"}"#,
    )
    .unwrap();
    assert!(store.import_directory().unwrap().is_empty());
    assert!(d.path().join("extra/profiles").is_dir());
    assert_eq!(
        store.current().loadlist[0].text("root"),
        Some("./extra/profiles/")
    );
}

#[test]
fn compat10_unwritable_directory_reports_source_and_keeps_valid_config_on_reload() {
    let d = tempfile::tempdir().unwrap();
    let mut store = ConfigStore::open(d.path()).unwrap();
    std::fs::write(d.path().join("file-parent"), b"do not overwrite").unwrap();
    let text = br#"{"loadlist":[{"name":"Blocked","type":"Legacy","skin":"./file-parent/sub/{USERNAME}.png"}]}"#;
    let path = d.path().join("CustomSkinLoader.json");
    std::fs::write(&path, text).unwrap();
    let error = store.reload().unwrap_err();
    assert!(error.contains("Blocked") && error.contains("file-parent"));
    assert_eq!(store.current().loadlist[0].name, "GameProfile");
    assert_eq!(std::fs::read(path).unwrap(), text);
    assert_eq!(
        std::fs::read(d.path().join("file-parent")).unwrap(),
        b"do not overwrite"
    );
}

#[test]
fn post_preview_java_utf8_bom_config_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("CustomSkinLoader.json");
    let bytes = "\u{feff}{\"loadlist\":[{\"name\":\"LocalSkin\",\"model\":\"slim\"}],\"cacheExpiry\":55,\"customOption\":true}";
    std::fs::write(&path, bytes).unwrap();
    let store = ConfigStore::open(dir.path()).unwrap();
    assert_eq!(store.current().cache_expiry, 55);
    assert_eq!(store.current().loadlist[0].text("model"), Some("slim"));
    assert_eq!(store.current().unknown["customOption"], json!(true));
    assert_eq!(std::fs::read(&path).unwrap(), bytes.as_bytes());
    store.save().unwrap();
    let next = ConfigStore::open(dir.path()).unwrap();
    assert_eq!(next.current().cache_expiry, 55);
    assert_eq!(next.current().loadlist[0].text("model"), Some("slim"));
    assert_eq!(next.current().unknown["customOption"], json!(true));
}

#[test]
fn post_preview_java_utf8_bom_extra_list_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = ConfigStore::open(dir.path()).unwrap();
    let source = dir.path().join("ExtraList/bom.json");
    let text = "\u{feff}{\"name\":\"BOM fixture\",\"type\":\"Legacy\",\"skin\":\"LocalSkin/{USERNAME}.png\",\"model\":\"slim\"}";
    std::fs::write(&source, text).unwrap();
    store.import_directory().unwrap();
    assert_eq!(store.current().loadlist[0].name, "BOM fixture");
    assert_eq!(store.current().loadlist[0].text("model"), Some("slim"));
    assert_eq!(std::fs::read(source.with_extension("json.imported")).unwrap(), text.as_bytes());
    assert_eq!(ConfigStore::open(dir.path()).unwrap().current().loadlist[0].name, "BOM fixture");
}

