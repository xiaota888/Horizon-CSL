use super::{http_fixture, tempfile, trust_local};
use crate::{config::Config, profile::{Profile, Property, resolver::Resolver}, error::Error};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{io::Write, sync::{Arc, atomic::AtomicBool}};

#[test]
fn p0_plus_post_omits_non_public_connection_addresses() {
    let cases = [
        ("direct localhost", Some("localhost:25565"), None),
        ("direct IPv4 loopback", Some("127.0.0.1:25565"), None),
        ("direct IPv6 loopback", Some("[::1]:25565"), None),
        ("direct RFC1918", Some("192.168.23.42:25565"), None),
        ("direct other private", Some("10.2.3.4:25565"), None),
        ("direct carrier NAT", Some("100.64.4.3:25565"), None),
        ("direct IPv6 ULA", Some("[fd01::2]:25565"), None),
        ("direct reserved", Some("192.0.2.2:25565"), None),
        ("invite token", Some("friend:fixture-code"), None),
        ("LAN discovery supplies no address", None, None),
        ("public IPv4", Some("1.1.1.1:25565"), Some("1.1.1.1:25565")),
        ("public IPv6", Some("[2606:4700:4700::1111]:25565"), Some("[2606:4700:4700::1111]:25565")),
    ];
    let (address, http) = http_fixture::Server::start(cases.len(), |_, stream| {
        let request = http_fixture::request(stream);
        assert!(request.starts_with("POST /Alice.json "));
        let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        let response = r#"{"skin":"fixture"}"#;
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).unwrap();
        body
    });
    let root = tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut config = Config::parse(&json!({"forceDisableCache":true,"loadlist":[
        {"name":"Plus","type":"CustomSkinAPIPlus","root":format!("http://{address}/")}
    ]}).to_string()).unwrap();
    trust_local(&mut config, address);
    for (_, input, _) in cases {
        assert!(resolver.resolve_context(&config, "Alice", 1, &Profile::default(), input).unwrap().skin.is_some());
    }
    let received = http.join().unwrap();
    let observed: Vec<_> = cases.iter().zip(&received).map(|((label, _, _), body)| {
        assert!(uuid::Uuid::parse_str(body["clientID"].as_str().unwrap()).is_ok());
        assert_eq!(body["gameVersion"], "26.3");
        assert_eq!(body["modVersion"], "15.1");
        (*label, body.get("serverAddress").and_then(Value::as_str))
    }).collect();
    println!("loopback provider observed address fields: {observed:?}");
    for ((label, actual), (_, _, expected)) in observed.into_iter().zip(cases) {
        assert_eq!(actual, expected, "{label}");
    }
}

#[test]
fn review_fix_plus_unconfirmed_hostname_still_posts_without_address() {
    let (address, http) = http_fixture::Server::start(1, |_, stream| {
        let request = http_fixture::request(stream);
        assert!(request.starts_with("POST /Alice.json "));
        let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        let response = r#"{"skin":"fixture"}"#;
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).unwrap();
        body
    });
    let root = tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut config = Config::parse(&json!({"loadlist":[
        {"name":"Plus","type":"CustomSkinAPIPlus","root":format!("http://{address}/")}
    ]}).to_string()).unwrap();
    trust_local(&mut config, address);
    assert!(resolver.resolve_context(&config, "Alice", 1, &Profile::default(), Some("joined.example.org")).unwrap().skin.is_some());
    let received = http.join().unwrap().remove(0);
    println!("unconfirmed session hostname field: {:?}", received.get("serverAddress"));
    assert!(received.get("serverAddress").is_none());
}

fn property(id: u128, slots: [Value; 3]) -> Property {
    let [skin, cape, wing] = slots;
    Property {
        name: "textures".into(),
        value: STANDARD.encode(json!({
            "profileId":format!("{id:032x}"),
            "textures":{"SKIN":skin,"CAPE":cape,"ELYTRA":wing}
        }).to_string()),
        signature: None,
    }
}

#[test]
fn p0_gameprofile_keeps_each_safe_slot_when_its_sibling_is_rejected() {
    let root = tempfile::tempdir().unwrap();
    let resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let config = Config::default();
    let valid = [
        json!({"url":"https://textures.minecraft.net/texture/skin","metadata":{"model":"slim"}}),
        json!({"url":"https://textures.minecraft.net/texture/cape"}),
        json!({"url":"https://textures.minecraft.net/texture/wing"}),
    ];
    assert!(resolver.server_property(&config, Some(1), &property(1, valid.clone())).is_ok());
    let invalid = [
        json!({"url":"https://untrusted.invalid/skin"}),
        json!({"url":"file:///cape.png"}),
        json!({"url":42}),
    ];
    let outcomes: Vec<_> = (0..3).map(|slot| {
        let mut candidate = valid.clone();
        candidate[slot] = invalid[slot].clone();
        resolver.server_property(&config, Some(1), &property(1, candidate))
    }).collect();
    println!("GameProfile partial outcomes: {:?}", outcomes);
    for (slot, checked) in outcomes.into_iter().enumerate() {
        let profile = checked.unwrap();
        assert_eq!([profile.skin.is_some(), profile.cape.is_some(), profile.elytra.is_some()],
            std::array::from_fn(|index| slot != index));
        if slot != 0 { assert_eq!(profile.model, crate::profile::Model::Slim); }
    }
    assert!(resolver.server_property(&config, Some(1), &property(1, invalid)).is_err());
    assert!(matches!(resolver.server_property(&config, Some(2), &property(1, valid.clone())), Err(Error::Security(_))));
    let mut bad_signature = property(1, valid);
    bad_signature.signature = Some("bad base64".into());
    assert!(matches!(resolver.server_property(&config, Some(1), &bad_signature), Err(Error::Security(_))));
}

#[test]
fn p0_plus_invalid_or_private_resolved_endpoints_and_provider_opt_out() {
    // The joined route and any later DNS answers are unavailable to this API.
    // All such names must produce the same omission without attempting a lookup.
    let expected = [
        ("private SRV then timeout", Some("private-timeout.example.org"), true, None),
        ("private SRV then public", Some("private-public.example.org"), true, None),
        ("public SRV then changed", Some("public-changed.example.org"), true, None),
        ("mixed DNS", Some("mixed.example.org"), true, None),
        ("DNS failed", Some("failure.example.org"), true, None),
        ("DNS no answers", Some("missing.example.org"), true, None),
        ("unconfirmed public hostname", Some("public.example.org"), true, None),
        ("confirmed public literal", Some("1.1.1.1:25565"), true, Some("1.1.1.1:25565")),
        ("invalid port", Some("public.example.org:65536"), true, None),
        ("invalid authority", Some("user@public.example.org"), true, None),
        ("provider opt-out", Some("1.1.1.1:25565"), false, None),
    ];
    let (address, http) = http_fixture::Server::start(expected.len(), |_, stream| {
        let request = http_fixture::request(stream);
        let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        let response = r#"{"skin":"fixture"}"#;
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).unwrap();
        body["serverAddress"].as_str().map(str::to_owned)
    });
    let root = tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut config = Config::parse(&json!({"forceDisableCache":true,"loadlist":[
        {"name":"Plus","type":"CustomSkinAPIPlus","root":format!("http://{address}/")}
    ]}).to_string()).unwrap();
    trust_local(&mut config, address);
    for (_, input, sharing, _) in expected {
        config.loadlist[0].options.insert("shareServerAddress".into(), json!(sharing));
        assert!(resolver.resolve_context(&config, "Alice", 1, &Profile::default(), input).unwrap().skin.is_some());
    }
    let received = http.join().unwrap();
    println!("hostname and opt-out cases: {received:?}");
    for (actual, (label, _, _, expected)) in received.iter().zip(expected) {
        println!("{label}: serverAddress={actual:?}");
        assert_eq!(actual.as_deref(), expected, "{label}");
    }
}

#[test]
fn p0_gameprofile_partial_slots_survive_memory_disk_and_provider_merge() {
    use crate::horizon::state::LoadResult;
    use std::io::Cursor;
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(width, height).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }
    let skin = png(64, 64);
    let wing = png(64, 32);
    let (address, http) = http_fixture::Server::start(10, move |index, stream| {
        let request = http_fixture::request(stream);
        assert!(!request.contains("rejected"));
        let body = if request.starts_with("GET /skin.png ") {
            &skin
        } else {
            assert!(request.starts_with("GET /wing.png "));
            &wing
        };
        if index < 2 {
            write!(stream, "HTTP/1.1 200 OK\r\nCache-Control: max-age=0\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
            stream.write_all(body).unwrap();
        } else {
            stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        }
    });
    let root = tempfile::tempdir().unwrap();
    let mut config = Config::parse(r#"{"enableLocalProfileCache":true,"loadlist":[
        {"name":"GameProfile","type":"GameProfile"},
        {"name":"Local","type":"Legacy","cape":"fallback.png"}
    ]}"#).unwrap();
    trust_local(&mut config, address);
    config.horizon_security.trusted_hosts[0].server_textures = true;
    let p = property(1, [
        json!({"url":format!("http://{address}/skin.png"),"metadata":{"model":"slim"}}),
        json!({"url":"https://forbidden.invalid/rejected"}),
        json!({"url":format!("http://{address}/wing.png")}),
    ]);
    let make = || Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut resolver = make();
    let checked = resolver.checked_server_property(&config, Some(1), &p).unwrap();
    let get = |resolver: &mut Resolver| match resolver.resolve_checked_for_render(
        &config, "Alice", 1, Ok(&checked), None, false,
    ) {
        LoadResult::Textures(value) => value,
        _ => panic!("expected the independently valid textures"),
    };
    let (live, render) = get(&mut resolver);
    assert!(live.authoritative);
    assert!(render.rejected_server_slots[1].is_some());
    assert!(render.slots[0].as_ref().unwrap().1 && render.slots[2].as_ref().unwrap().1);
    assert!(live.profile.cape.is_none());
    let snapshot = std::fs::read_dir(root.path().join("ProfileCache")).unwrap()
        .next().unwrap().unwrap().path();
    let cached: Value = serde_json::from_slice(&std::fs::read(&snapshot).unwrap()).unwrap();
    assert!(cached["cape"].is_null());
    assert_eq!(cached["model"], "Slim");
    assert_eq!(cached["origins"][0]["server"], true);
    assert_eq!(cached["origins"][2]["server"], true);
    assert!(!std::fs::read_to_string(&snapshot).unwrap().contains("forbidden.invalid"));
    // Fresh resolver, live texture server returns 503. This enters the disk Profile path.
    let (restored, render) = get(&mut make());
    assert!(!restored.authoritative);
    assert_eq!(restored.profile, live.profile);
    assert!(render.rejected_server_slots[1].is_some() && render.slots[1].is_none());
    http.join().unwrap();
    // Serve a deterministic fresh HTTP cache for the accepted bytes, then add an independent
    // local fallback. An elapsed Profile TTL lets the lower source supply the missing slot.
    for entry in std::fs::read_dir(root.path().join("caches/horizon-csl")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) == Some("cache") {
            let mut stored: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            stored["expiry"] = json!(u64::MAX);
            stored["freshness"] = json!(600);
            std::fs::write(&path, stored.to_string()).unwrap();
        }
    }
    let (in_memory, _) = get(&mut resolver);
    assert_eq!(in_memory.profile, live.profile);
    std::fs::write(root.path().join("fallback.png"), png(64, 32)).unwrap();
    let (merged, render) = get(&mut make());
    assert_eq!(merged.profile.cape.as_deref(), Some("fallback.png"));
    assert!(!render.slots[1].as_ref().unwrap().1);
    assert!(render.slots[0].as_ref().unwrap().1 && render.slots[2].as_ref().unwrap().1);
    assert_eq!(merged.profile.model, crate::profile::Model::Slim);
    println!("partial disk recovery and independent Cape fallback preserved server slot ownership");
}
