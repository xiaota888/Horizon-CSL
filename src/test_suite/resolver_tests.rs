use super::tempfile;
use crate::horizon::state::LoadResult;

#[test]
fn second_phase_legacy_java_default_model_is_explicit_and_round_trips() {
    use crate::profile::{Model, Profile, resolver::Resolver};
    use std::sync::{Arc, atomic::AtomicBool};

    let dir = tempfile::tempdir().unwrap();
    image::RgbaImage::new(64, 64).save(dir.path().join("skin.png")).unwrap();
    for (suffix, model) in [
        ("", Model::Auto),
        (r#","model":null"#, Model::Auto),
        (r#","horizonJavaLegacyModel":true"#, Model::Classic),
        (r#","horizonJavaLegacyModel":true,"model":null"#, Model::Classic),
        (r#","horizonJavaLegacyModel":true,"model":"auto""#, Model::Auto),
        (r#","horizonJavaLegacyModel":true,"model":"slim""#, Model::Slim),
    ] {
        let json = format!(r#"{{"loadlist":[{{"type":"Legacy","skin":"skin.png"{suffix}}}]}}"#);
        let config = crate::config::Config::parse(&json).unwrap();
        let persisted = serde_json::to_string(&config).unwrap();
        let mut resolver = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let resolved = resolver.resolve(&crate::config::Config::parse(&persisted).unwrap(), "Alice", 42,
            &Profile::default()).unwrap();
        assert_eq!(resolved.skin.as_deref(), Some("skin.png"));
        assert_eq!(resolved.model, model);
    }
}

#[test]
fn stage1_default_provider_endpoints_keep_java_paths_queries_and_formats() {
    use serde_json::json;
    let cases = [
        (
            "LittleSkin",
            "root",
            "https://littleskin.cn/csl/",
            "/csl/Alice.json",
        ),
        (
            "BlessingSkin",
            "root",
            "https://skin.prinzeugen.net/",
            "/Alice.json",
        ),
        (
            "ElyBy",
            "root",
            "http://skinsystem.ely.by/textures/",
            "/textures/Alice",
        ),
        (
            "TLauncher",
            "root",
            "https://auth.tlauncher.org/skin/profile/texture/login/",
            "/skin/profile/texture/login/Alice",
        ),
        (
            "GlitchlessGames",
            "root",
            "https://games.glitchless.ru/api/minecraft/users/profiles/textures/?nickname=",
            "/api/minecraft/users/profiles/textures/?nickname=Alice",
        ),
        (
            "OptiFine",
            "cape",
            "https://optifine.net/capes/{USERNAME}.png",
            "/capes/Alice.png",
        ),
        (
            "CloakPlus",
            "cape",
            "http://161.35.130.99/capes/{USERNAME}.png",
            "/capes/Alice.png",
        ),
    ];
    let defaults = Config::default();
    for (name, field, java_url, target) in cases {
        let mut source = defaults
            .loadlist
            .iter()
            .find(|source| source.name == name)
            .unwrap()
            .clone();
        assert_eq!(source.text(field), Some(java_url));
        let body = match source.api.as_str() {
            "CustomSkinAPI" => br#"{"textures":{"slim":"skin-id","cape":"cape-id"}}"#.to_vec(),
            "ElyByAPI" => br#"{"SKIN":{"url":"https://textures.minecraft.net/texture/fixture","metadata":{"model":"slim"}}}"#.to_vec(),
            "Legacy" => {
                let mut png = std::io::Cursor::new(Vec::new());
                image::RgbaImage::new(64, 32).write_to(&mut png, image::ImageFormat::Png).unwrap();
                png.into_inner()
            }
            other => panic!("no fixture for {other}"),
        };
        let (addr, server) = super::network_tests::responses(vec![("200 OK", body)]);
        let (_, host_path) = java_url.split_once("://").unwrap();
        let (_, path) = host_path.split_once('/').unwrap();
        let base = format!("http://{addr}/{path}");
        source.options.insert(field.into(), json!(base));
        let mut config = Config::parse(&json!({"loadlist":[source]}).to_string()).unwrap();
        super::trust_local(&mut config, addr);
        let root = tempfile::tempdir().unwrap();
        let mut resolver =
            Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let profile = resolver
            .resolve(&config, "Alice", 42, &Profile::default())
            .unwrap();
        match source.api.as_str() {
            "CustomSkinAPI" => {
                assert_eq!(profile.skin, Some(format!("{base}textures/skin-id")));
                assert_eq!(profile.cape, Some(format!("{base}textures/cape-id")));
                assert_eq!(profile.model, crate::profile::Model::Slim);
            }
            "ElyByAPI" => {
                assert_eq!(
                    profile.skin.as_deref(),
                    Some("https://textures.minecraft.net/texture/fixture")
                );
                assert_eq!(profile.model, crate::profile::Model::Slim);
            }
            _ => assert_eq!(profile.cape, Some(format!("http://{addr}{target}"))),
        }
        let wire = server.join().unwrap();
        assert!(wire[0].starts_with(&format!("GET {target} ")));
        println!(
            "{name}: default={java_url}, wire={:?}, profile={profile:?}",
            wire[0]
        );
    }
    let default_policy = crate::security::Policy::for_config(&defaults);
    for url in [
        "http://skinsystem.ely.by/textures/Alice",
        "http://161.35.130.99/capes/Alice.png",
    ] {
        assert!(matches!(
            default_policy.validate(url, crate::security::Purpose::Provider),
            Err(crate::error::Error::Security(_))
        ));
    }
}

#[test]
fn stage1_custom_uniskin_uses_configured_get_and_ordered_models() {
    use serde_json::json;
    let (addr, server) = super::network_tests::responses(vec![("200 OK",
        br#"{"skins":{"default":"classic-id","slim":"slim-id"},"model_preference":["slim","default"],"cape":"cape-id"}"#.to_vec())
    ]);
    let mut cfg = Config::parse(
        &json!({"loadlist":[{"name":"Uni", "type":"UniSkinAPI",
        "root":format!("http://{addr}/uni/"),"userAgent":"fixture/{CSL_VERSION}"}]})
        .to_string(),
    )
    .unwrap();
    super::trust_local(&mut cfg, addr);
    let root = tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let profile = resolver
        .resolve(&cfg, "Alice", 42, &Profile::default())
        .unwrap();
    assert_eq!(
        profile.skin,
        Some(format!("http://{addr}/uni/textures/slim-id"))
    );
    assert_eq!(
        profile.cape,
        Some(format!("http://{addr}/uni/textures/cape-id"))
    );
    assert_eq!(profile.model, crate::profile::Model::Slim);
    let wire = server.join().unwrap();
    assert!(wire[0].starts_with("GET /uni/Alice.json "));
    assert!(
        wire[0]
            .to_ascii_lowercase()
            .contains("user-agent: fixture/15.1")
    );
    println!("UniSkin: wire={:?}, profile={profile:?}", wire[0]);
}

#[test]
fn compat11_rejected_metadata_does_not_stick_in_http_cache() {
    let (addr, server) = super::network_tests::responses(vec![
        (
            "200 OK\r\nETag: broken\r\nCache-Control: max-age=600",
            br#"{"skins":[]}"#.to_vec(),
        ),
        (
            "200 OK\r\nETag: good\r\nCache-Control: no-cache",
            br#"{"skin":"valid"}"#.to_vec(),
        ),
        ("304 Not Modified", vec![]),
    ]);
    let d = tempfile::tempdir().unwrap();
    let mut c = Config::parse(&format!(
        r#"{{"cacheExpiry":0,"loadlist":[{{"type":"CustomSkinAPI","root":"http://{addr}/"}}]}}"#
    ))
    .unwrap();
    super::trust_local(&mut c, addr);
    let mut r = Resolver::new(d.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let server_profile = Profile::default();
    assert!(matches!(
        r.resolve_result(&c, "Alice", 7, &server_profile, None),
        LoadResult::ProfileFailure(_)
    ));
    for _ in 0..2 {
        let LoadResult::Textures(result) = r.resolve_result(&c, "Alice", 7, &server_profile, None)
        else {
            panic!("updated profile not available");
        };
        assert_eq!(
            result.profile.skin,
            Some(format!("http://{addr}/textures/valid"))
        );
    }
    let urls = server.join().unwrap();
    assert!(!urls[1].to_ascii_lowercase().contains("if-none-match:"));
    assert!(urls[2].to_ascii_lowercase().contains("if-none-match: good"));
}

#[test]
fn compat11_mojang_session_rejects_wrong_uuid_and_malformed_envelope() {
    for (body, expected) in [
        (
            br#"{"id":"00000000000000000000000000000008","properties":[]}"#.as_slice(),
            false,
        ),
        (br#"[]"#.as_slice(), false),
        (
            br#"{"id":"00000000000000000000000000000007","properties":[]}"#.as_slice(),
            true,
        ),
    ] {
        let (addr, server) = super::network_tests::responses(vec![
            (
                "200 OK",
                br#"[{"id":"00000000000000000000000000000007"}]"#.to_vec(),
            ),
            ("200 OK", body.to_vec()),
        ]);
        let d = tempfile::tempdir().unwrap();
        let mut c = Config::parse(&format!(r#"{{"loadlist":[{{"type":"MojangAPI","apiRoot":"http://{addr}/","sessionRoot":"http://{addr}/"}}]}}"#)).unwrap();
        super::trust_local(&mut c, addr);
        let mut r = Resolver::new(d.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let result = r.resolve_result(&c, "Alice", 7, &Profile::default(), None);
        assert!(if expected {
            matches!(result, LoadResult::NoTextures)
        } else {
            matches!(result, LoadResult::ProfileFailure(_))
        });
        assert_eq!(server.join().unwrap().len(), 2);
    }
}

#[test]
fn compat11_confirmed_http_absence_retires_stale_metadata_offline() {
    for status in ["204 No Content", "404 Not Found"] {
        let (addr, server) = super::network_tests::responses(vec![
            (
                "200 OK\r\nCache-Control: max-age=0",
                br#"{"skin":"old"}"#.to_vec(),
            ),
            (status, vec![]),
        ]);
        let d = tempfile::tempdir().unwrap();
        let mut c = Config::parse(&format!(r#"{{"cacheExpiry":0,"enableLocalProfileCache":true,"loadlist":[{{"type":"CustomSkinAPI","root":"http://{addr}/"}}]}}"#)).unwrap();
        super::trust_local(&mut c, addr);
        let mut r = Resolver::new(d.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let p = Profile::default();
        assert!(matches!(
            r.resolve_result(&c, "Alice", 7, &p, None),
            LoadResult::Textures(_)
        ));
        assert!(
            matches!(
                r.resolve_result(&c, "Alice", 7, &p, None),
                LoadResult::NoTextures
            ),
            "{status}"
        );
        assert_eq!(server.join().unwrap().len(), 2);
        assert!(
            matches!(
                r.fork().resolve_result(&c, "Alice", 7, &p, None),
                LoadResult::NetworkFailure(_)
            ),
            "{status}"
        );
    }
}

#[test]
fn compat11_wynntils_unpadded_base64_decodes_and_retains_security_policy() {
    let d = tempfile::tempdir().unwrap();
    let r = Resolver::new(d.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let c = Config::default();
    let inline = "data:image/png;base64,aGVs\nbG8";
    assert_eq!(r.bytes(inline, &c, None).unwrap(), b"hello");
    assert!(
        r.bytes_for(inline, &c, None, crate::security::Purpose::ServerTexture)
            .is_err()
    );
}

#[test]
fn compat9_rejected_remote_texture_yields_only_its_slot() {
    let (addr, server) = super::http_fixture::Server::start(1, |_, stream| {
        super::http_fixture::request(stream);
        respond(
            stream,
            r#"{"SKIN":{"url":"http://example.org/blocked"},"CAPE":{"url":"https://textures.minecraft.net/texture/c"}}"#,
        );
    });
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("Alice.json"),
        br#"{"skin":"local","cape":"later"}"#,
    )
    .unwrap();
    let mut c = Config::parse(
        &serde_json::json!({"loadlist":[
        {"type":"ElyByAPI","root":format!("http://{addr}/")},
        {"type":"CustomSkinAPI","root":"./"}]})
        .to_string(),
    )
    .unwrap();
    super::trust_local(&mut c, addr);
    let mut r = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let crate::horizon::state::LoadResult::Textures(result) =
        r.resolve_result(&c, "Alice", 1, &Profile::default(), None)
    else {
        panic!("missing fallback")
    };
    assert_eq!(result.profile.skin.as_deref(), Some("./textures/local"));
    assert_eq!(
        result.profile.cape.as_deref(),
        Some("https://textures.minecraft.net/texture/c")
    );
    assert!(!result.authoritative);
    server.join().unwrap();
}

#[test]
fn compat9_empty_mojang_lookup_allows_authoritative_fallback() {
    use crate::horizon::state::LoadResult;
    for (body, authoritative) in [("[]", true), ("{}", false), ("[{}]", false)] {
        let (addr, server) = super::http_fixture::Server::start(1, move |_, stream| {
            assert!(super::http_fixture::request(stream).starts_with("POST /profiles/minecraft "));
            respond(stream, body);
        });
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Alice.json"), br#"{"cape":"c"}"#).unwrap();
        let mut c = Config::parse(
            &serde_json::json!({"loadlist":[
            {"name":"Mojang","apiRoot":format!("http://{addr}/")},
            {"type":"CustomSkinAPI","root":"./"}]})
            .to_string(),
        )
        .unwrap();
        super::trust_local(&mut c, addr);
        let mut r = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let LoadResult::Textures(result) =
            r.resolve_result(&c, "Alice", 1, &Profile::default(), None)
        else {
            panic!("fallback missing")
        };
        assert_eq!(result.profile.cape.as_deref(), Some("./textures/c"));
        assert_eq!(result.authoritative, authoritative, "{body}");
        server.join().unwrap();
    }
}

#[test]
fn compat9_mojang_lookup_respects_provider_user_agent() {
    let (addr, server) = super::http_fixture::Server::start(4, |_, stream| {
        let req = super::http_fixture::request(stream);
        let id = if req.contains("Station-A") { 1 } else { 2 };
        if req.starts_with("POST ") {
            respond(stream, &format!(r#"[{{"id":"{id:032x}","name":"Alice"}}]"#));
        } else {
            assert!(req.starts_with(&format!("GET /session/minecraft/profile/{id:032x} ")));
            respond(stream, r#"{"properties":[]}"#);
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let mut r = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    for agent in ["Station-A", "Station-B"] {
        let mut c = Config::parse(&serde_json::json!({"loadlist":[{"name":"Mojang",
            "apiRoot":format!("http://{addr}/"),"sessionRoot":format!("http://{addr}/"),"userAgent":agent}]}).to_string()).unwrap();
        super::trust_local(&mut c, addr);
        assert!(matches!(
            r.resolve_result(&c, "Alice", 1, &Profile::default(), None),
            crate::horizon::state::LoadResult::NoTextures
        ));
    }
    server.join().unwrap();
}

#[test]
fn compat8_legacy_failure_preserves_other_slots_and_allows_fallback() {
    let (addr, server) = super::network_tests::responses(vec![("503 Unavailable", vec![]); 2]);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("skin.png"), b"local").unwrap();
    std::fs::write(dir.path().join("wing.png"), b"local").unwrap();
    std::fs::write(dir.path().join("Alice.json"), br#"{"cape":"next"}"#).unwrap();
    let mut c = Config::parse(&serde_json::json!({"enableLocalProfileCache":true,"loadlist":[
        {"name":"Primary","type":"Legacy","skin":"skin.png","cape":format!("http://{addr}/cape"),"elytra":"wing.png"},
        {"name":"Backup","type":"CustomSkinAPI","root":"./"}]}).to_string()).unwrap();
    super::trust_local(&mut c, addr);
    let mut r = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let crate::horizon::state::LoadResult::Textures(result) =
        r.resolve_result(&c, "Alice", 7, &Profile::default(), None)
    else {
        panic!("partial profile missing")
    };
    assert!(!result.authoritative);
    assert_eq!(result.profile.skin.as_deref(), Some("skin.png"));
    assert_eq!(result.profile.elytra.as_deref(), Some("wing.png"));
    assert_eq!(result.profile.cape.as_deref(), Some("./textures/next"));
    assert_eq!(server.join().unwrap().len(), 2);
}

#[test]
fn compat8_local_wynntils_does_not_need_a_mojang_identity() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("user.json"),
        br#"{"user":{"cosmetics":{"hasCape":true,"texture":"AQID"}}}"#,
    )
    .unwrap();
    let c = Config::parse(
        r#"{"loadlist":[{"name":"Offline","type":"WynntilsAPI","root":"user.json"}]}"#,
    )
    .unwrap();
    let mut r = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let p = r
        .resolve(&c, "CSL_Offline_268", 7, &Profile::default())
        .unwrap();
    assert_eq!(p.cape.as_deref(), Some("data:image/png;base64,AQID"));
}

#[test]
fn legacy_check_png_skips_html_but_keeps_other_slots_and_fallback() {
    let (addr, server) = super::network_tests::responses(vec![("200 OK", b"<html>".to_vec())]);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("cape.png"), b"local").unwrap();
    std::fs::write(dir.path().join("Alice.json"), br#"{"skin":"good"}"#).unwrap();
    let mut config = Config::parse(&serde_json::json!({"loadlist":[
        {"type":"Legacy","name":"gate","checkPNG":true,"skin":format!("http://{addr}/skin"),"cape":"cape.png"},
        {"type":"CustomSkinAPI","name":"fallback","root":"./"}
    ]}).to_string()).unwrap();
    super::trust_local(&mut config, addr);
    let mut resolver = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let profile = resolver
        .resolve(&config, "Alice", 1, &Profile::default())
        .unwrap();
    server.join().unwrap();
    assert_eq!(profile.skin.as_deref(), Some("./textures/good"));
    assert_eq!(profile.cape.as_deref(), Some("cape.png"));
}

#[test]
fn non_authoritative_profile_cannot_replace_complete_disk_profile() {
    use crate::horizon::state::LoadResult;
    let dir = tempfile::tempdir().unwrap();
    let (address, server) = super::network_tests::responses(vec![
        (
            "200 OK\r\nCache-Control: no-store",
            br#"{"cape":"original-cape"}"#.to_vec(),
        ),
        ("503 Service Unavailable", Vec::new()),
        ("503 Service Unavailable", Vec::new()),
        ("503 Service Unavailable", Vec::new()),
        ("503 Service Unavailable", Vec::new()),
    ]);
    let mut config = Config::parse(
        &serde_json::json!({
            "enableLocalProfileCache": true, "cacheExpiry": 0,
            "loadlist":[{"name":"LocalSkin","type":"CustomSkinAPI","root":"local/"},
            {"name":"Cape","type":"CustomSkinAPI","root":format!("http://{address}/")}]
        })
        .to_string(),
    )
    .unwrap();
    // 该测试只检查 ProfileCache，不允许 HTTP 的离线缓存代替来源失败。
    super::trust_local(&mut config, address);
    let root = dir.path();
    let skin = root.join("local/Alice.json");
    std::fs::create_dir_all(skin.parent().unwrap()).unwrap();
    std::fs::write(&skin, br#"{"skin":"original-skin"}"#).unwrap();
    let resolver = || Resolver::new(root.into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut active = resolver();
    let input = Profile::default();
    let original = active.resolve(&config, "Alice", 1, &input).unwrap();
    assert!(original.skin.is_some() && original.cape.is_some());
    let mut cache = std::fs::read_dir(root.join("ProfileCache")).unwrap();
    let path = cache.next().unwrap().unwrap().path();
    let before = std::fs::read(&path).unwrap();
    for entry in std::fs::read_dir(root.join("caches/horizon-csl"))
        .into_iter()
        .flatten()
        .flatten()
    {
        std::fs::remove_file(entry.path()).unwrap();
    }
    std::fs::write(&skin, br#"{"skin":"updated"}"#).unwrap();
    let LoadResult::Textures(partial) = active.resolve_result(&config, "Alice", 1, &input, None)
    else {
        panic!("skin should still load");
    };
    assert!(!partial.authoritative);
    assert_eq!(
        partial.profile.skin.as_deref(),
        Some("local/textures/updated")
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
    drop(active);
    std::fs::remove_file(&skin).unwrap();
    let mut restarted = resolver();
    assert_eq!(
        restarted.resolve(&config, "Alice", 1, &input).unwrap(),
        original
    );
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 5);
    assert!(requests.iter().all(|r| r.starts_with("GET /Alice.json ")));
}

#[test]
fn confirmed_empty_profile_retires_the_offline_copy() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let source = root.join("local/Alice.json");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, br#"{"skin":"previous","cape":"previous-cape"}"#).unwrap();
    let config = Config::parse(r#"{"enableLocalProfileCache":true,"cacheExpiry":0,"loadlist":[{"name":"Local","type":"CustomSkinAPI","root":"local/"}]}"#).unwrap();
    let mut resolver = Resolver::new(root.into(), Arc::new(AtomicBool::new(false))).unwrap();
    let input = Profile::default();
    assert!(resolver.resolve(&config, "Alice", 1, &input).is_ok());
    std::fs::remove_file(&source).unwrap();
    assert!(matches!(
        resolver.resolve(&config, "Alice", 1, &input),
        Err(crate::error::Error::NotFound)
    ));
    assert_eq!(
        std::fs::read_dir(root.join("ProfileCache"))
            .unwrap()
            .count(),
        0
    );
    std::fs::write(&source, b"broken").unwrap();
    assert!(resolver.resolve(&config, "Alice", 1, &input).is_err());
}
use crate::{
    config::Config,
    profile::{Model, Profile, resolver::Resolver},
};
use std::sync::{Arc, atomic::AtomicBool};

#[test]
fn server_validation_failure_falls_back_and_preserves_failure_class_and_cache_boundaries() {
    use crate::{error::Error, horizon::state::LoadResult};
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Alice.png"), b"local fixture").unwrap();
    let mut resolver = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut c = Config::parse(r#"{"enableLocalProfileCache":true,"loadlist":[{"name":"Server","type":"GameProfile"},{"name":"Local","type":"Legacy","skin":"Alice.png"}]}"#).unwrap();
    let empty = Profile::default();
    // 预热一个成功缓存，随后签名或公钥网络失败必须重新查询本地来源。
    assert!(matches!(
        resolver.resolve_result(&c, "Alice", 1, &empty, None),
        LoadResult::Textures(_)
    ));
    for failure in [
        Error::Security("bad signature".into()),
        Error::Network("public key service offline".into()),
    ] {
        let LoadResult::Textures(r) =
            resolver.resolve_server_result(&c, "Alice", 1, Err(&failure), None)
        else {
            panic!("fallback required")
        };
        assert_eq!(r.profile.skin.as_deref(), Some("Alice.png"));
        assert!(!r.authoritative);
    }
    std::fs::remove_file(dir.path().join("Alice.png")).unwrap();
    assert!(matches!(
        resolver.resolve_server_result(
            &c,
            "Alice",
            1,
            Err(&Error::Security("bad signature".into())),
            None
        ),
        LoadResult::ProfileFailure(_)
    ));
    assert!(matches!(
        resolver.resolve_server_result(
            &c,
            "Alice",
            1,
            Err(&Error::Network("keys offline".into())),
            None
        ),
        LoadResult::NetworkFailure(_)
    ));
    c.force_disable_cache = true;
    assert!(matches!(
        resolver.resolve_result(&c, "Alice", 1, &empty, None),
        LoadResult::NoTextures
    ));
    // 同 UUID 已验证新属性必须保留优先级；失败状态不得污染成功缓存。
    let verified = Profile {
        skin: Some("https://textures.minecraft.net/texture/verified".into()),
        ..Profile::default()
    };
    c.force_load_all_textures = false;
    let LoadResult::Textures(r) =
        resolver.resolve_server_result(&c, "Alice", 1, Ok(&verified), None)
    else {
        panic!("verified profile required")
    };
    assert_eq!(r.profile, verified);
    assert!(r.authoritative);
    c.loadlist.retain(|s| s.api != "GameProfile");
    assert!(matches!(
        resolver.resolve_server_result(
            &c,
            "Alice",
            1,
            Err(&Error::Security("unused".into())),
            None
        ),
        LoadResult::NoTextures
    ));
}
#[test]
fn sources_fill_missing_textures_in_user_order_and_cache_expires() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("one")).unwrap();
    std::fs::create_dir_all(dir.path().join("two")).unwrap();
    std::fs::write(
        dir.path().join("one/Alice.json"),
        r#"{"skins":{"slim":"first"}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("two/Alice.json"),
        r#"{"skin":"second","cape":"cape"}"#,
    )
    .unwrap();
    let mut config=Config::parse(r#"{"loadlist":[{"name":"One","type":"CustomSkinAPI","root":"one/"},{"name":"Two","type":"CustomSkinAPI","root":"two/"}]}"#).unwrap();
    let mut resolver = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let profile = resolver
        .resolve(&config, "Alice", 7, &Profile::default())
        .unwrap();
    assert_eq!(profile.skin.as_deref(), Some("one/textures/first"));
    assert_eq!(profile.model, Model::Slim);
    assert_eq!(profile.cape.as_deref(), Some("two/textures/cape"));
    std::fs::write(dir.path().join("one/Alice.json"), r#"{"skin":"updated"}"#).unwrap();
    assert_eq!(
        resolver
            .resolve(&config, "Alice", 7, &Profile::default())
            .unwrap(),
        profile
    );
    config.force_disable_cache = true;
    assert_eq!(
        resolver
            .resolve(&config, "Alice", 7, &Profile::default())
            .unwrap()
            .skin
            .as_deref(),
        Some("one/textures/updated")
    );
}
#[test]
fn enabled_server_profile_has_priority_and_can_be_removed_by_user() {
    let dir = tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut config = Config::parse(
        r#"{"forceLoadAllTextures":false,"loadlist":[{"name":"Server","type":"GameProfile"}]}"#,
    )
    .unwrap();
    let server = Profile {
        skin: Some("server".into()),
        ..Profile::default()
    };
    assert_eq!(
        resolver.resolve(&config, "Alice", 1, &server).unwrap(),
        server
    );
    config.loadlist.clear();
    assert!(resolver.resolve(&config, "Alice", 1, &server).is_err());
}
#[test]
fn local_path_traversal_is_rejected_and_plus_client_id_persists() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("config");
    let resolver = Resolver::new(root.clone(), Arc::new(AtomicBool::new(false))).unwrap();
    let id = std::fs::read_to_string(root.join("CustomSkinAPIPlus-ClientID")).unwrap();
    std::fs::write(dir.path().join("outside.png"), b"private").unwrap();
    assert!(
        resolver
            .bytes("../outside.png", &Config::default(), None)
            .is_err()
    );
    let _resolver = Resolver::new(root.clone(), Arc::new(AtomicBool::new(false))).unwrap();
    assert_eq!(
        std::fs::read_to_string(root.join("CustomSkinAPIPlus-ClientID")).unwrap(),
        id
    );
}

fn respond(stream: &mut std::net::TcpStream, body: &str) {
    use std::io::Write;
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    )
    .unwrap();
}
#[test]
fn mojang_uuid_cache_survives_profile_key_changes_without_another_post() {
    use base64::Engine;
    let (address, server) = super::http_fixture::Server::start(2, |index, stream| {
        if index == 0 {
            let request = super::http_fixture::request(stream);
            assert!(request.starts_with("POST /profiles/minecraft "));
            assert!(request.ends_with(r#"["Alice"]"#));
            respond(
                stream,
                r#"[{"id":"00000000000000000000000000000001","name":"Alice"}]"#,
            );
            return;
        }
        assert!(
            super::http_fixture::request(stream)
                .starts_with("GET /session/minecraft/profile/00000000000000000000000000000001 ")
        );
        let value = base64::engine::general_purpose::STANDARD.encode(
            r#"{"textures":{"SKIN":{"url":"https://textures.minecraft.net/texture/test"}}}"#,
        );
        respond(
            stream,
            &serde_json::json!({"properties":[{"name":"textures","value":value}]}).to_string(),
        );
    });
    let dir = tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut config=Config::parse(&serde_json::json!({"loadlist":[{"name":"Mojang","type":"MojangAPI","apiRoot":format!("http://{address}/"),"sessionRoot":format!("http://{address}/")}]}).to_string()).unwrap();
    super::trust_local(&mut config, address);
    assert!(
        resolver
            .resolve(&config, "Alice", 1, &Profile::default())
            .is_ok()
    );
    server.join().unwrap();
    assert_eq!(
        resolver
            .resolve(&config, "Alice", 2, &Profile::default())
            .unwrap()
            .skin
            .as_deref(),
        Some("https://textures.minecraft.net/texture/test")
    );
}
#[test]
fn plus_post_contains_public_server_address_only_for_remote_context() {
    let (address, server) = super::http_fixture::Server::start(2, |index, stream| {
        let remote = index == 1;
        let request = super::http_fixture::request(stream);
        assert!(request.starts_with("POST /Alice.json "));
        let body: serde_json::Value =
            serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["gameVersion"], "26.3");
        assert_eq!(body["modVersion"], "15.1");
        assert!(uuid::Uuid::parse_str(body["clientID"].as_str().unwrap()).is_ok());
        if remote {
            assert_eq!(body["serverAddress"], "1.1.1.1:25565");
        } else {
            assert!(body.get("serverAddress").is_none());
        }
        respond(stream, r#"{"skin":"fixture"}"#);
    });
    let dir = tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut config=Config::parse(&serde_json::json!({"loadlist":[{"name":"Plus","type":"CustomSkinAPIPlus","root":format!("http://{address}/")}]}).to_string()).unwrap();
    super::trust_local(&mut config, address);
    resolver
        .resolve_context(&config, "Alice", 1, &Profile::default(), None)
        .unwrap();
    resolver
        .resolve_context(
            &config,
            "Alice",
            1,
            &Profile::default(),
            Some("1.1.1.1:25565"),
        )
        .unwrap();
    server.join().unwrap();
}
