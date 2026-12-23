// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::{config::Config, horizon::Identity, texture};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::sync::{Arc, atomic::AtomicBool};

#[path = "cape_compat_runtime_tests.rs"]
mod cape_compat_runtime_tests;

#[test]
fn review_fix_all_gameprofile_slots_rejected_can_retire_ready() {
    let root = crate::test_suite::tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let config = Config::parse(r#"{"loadlist":[{"name":"Server","type":"GameProfile"}]}"#).unwrap();
    let mut identity = Identity::new(1, "Alice".into());
    identity.player = true;
    identity.texture_property = Some(STANDARD.encode(r#"{"profileId":"00000000000000000000000000000001","textures":{
        "SKIN":{"url":"https://revoked.example.org/skin"},
        "CAPE":{"url":"https://revoked.example.org/cape"},
        "ELYTRA":{"url":"https://revoked.example.org/wing"}}}"#));
    let result = load(&mut resolver, &config, &identity);
    if let LoadResult::ProfileFailure(reason) = &result {
        println!("Runtime would keep old Ready on ProfileFailure: {reason}");
    }
    let LoadResult::Textures(ready) = result else { panic!("missing scoped rejection") };
    assert_eq!(ready.rejected_server, [true; 3]);
}

#[test]
fn review_fix_revalidate_ready_before_refresh_preserves_other_sources_and_network_fallback() {
    use crate::test_suite::{network_tests::responses, trust_local};
    use std::io::Cursor;
    fn png(height: u32, color: u8) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(64, height, image::Rgba([color, 20, 30, 255]))
            .write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }
    let (address, fixture) = responses(vec![
        ("200 OK", png(64, 1)), ("200 OK", png(32, 2)),
        ("503 Service Unavailable", vec![]), ("503 Service Unavailable", vec![]),
        ("200 OK", png(64, 3)), ("200 OK", png(32, 4)),
    ]);
    let root = crate::test_suite::tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut config = Config::parse(r#"{"forceDisableCache":true,"loadlist":[
        {"name":"Server","type":"GameProfile"},
        {"name":"Local","type":"Legacy","cape":"{USERNAME}-cape.png"}
    ]}"#).unwrap();
    trust_local(&mut config, address);
    config.horizon_security.trusted_hosts[0].server_textures = true;
    std::fs::write(root.path().join("Alice-cape.png"), png(32, 5)).unwrap();
    let mut alice = Identity::new(1, "Alice".into());
    alice.player = true;
    alice.texture_property = Some(STANDARD.encode(serde_json::json!({"profileId":format!("{:032x}",alice.uuid),
        "textures":{"SKIN":{"url":format!("http://{address}/skin.png")},
        "ELYTRA":{"url":format!("http://{address}/elytra.png")}}}).to_string()));
    let LoadResult::Textures(initial) = load(&mut resolver, &config, &alice) else {
        panic!("failed to load initial server Skin/Elytra and local Cape");
    };
    assert!(initial.skin.as_ref().is_some() && initial.cape.as_ref().is_some() && initial.elytra.as_ref().is_some());
    let old_skin = initial.skin.as_ref().unwrap().location.clone();
    let retired_skin_pixels = Arc::downgrade(&initial.skin.as_ref().unwrap().rgba);
    let cape = initial.cape.as_ref().unwrap().location.clone();
    // Use just one transient request path, keeping the surviving local Cape.
    let mut skin_only = alice.clone();
    skin_only.texture_property = Some(STANDARD.encode(serde_json::json!({
        "profileId":format!("{:032x}",alice.uuid),"textures":{"SKIN":{"url":format!("http://{address}/skin.png")}}
    }).to_string()));
    let LoadResult::Textures(temporary) = load(&mut resolver, &config, &skin_only) else {
        panic!("503 should still resolve the local Cape");
    };
    assert!(matches!(temporary.skin, Change::Keep));
    let mut retained = initial.clone();
    retained.merge(temporary);
    assert_eq!(retained.skin.as_ref().unwrap().location, old_skin);
    drop(retained);

    let now = Instant::now();
    let mut record = Record {
        ready: Some(initial), pending: false, generation: 0, ticket: 3, failure: None,
        last: now, seen: now, uuid_retry_after: Duration::ZERO, task: None,
    };
    let mut revoked = config.clone();
    revoked.horizon_security.trusted_hosts[0].server_textures = false;
    let settings = Settings::new(1, &revoked);
    record.refresh_settings(&alice, &settings, now);
    let ready = record.ready.as_ref().unwrap();
    assert!(ready.skin.as_ref().is_none() && ready.elytra.as_ref().is_none());
    assert_eq!(ready.cape.as_ref().unwrap().location, cape);
    assert!(!ready.signed_skin);
    assert!(record.due(now, 600, false));
    // The decoded cache can retain bounded pixel bytes; removing the Ready
    // reference must not keep a separate texture in the live roster.
    assert_eq!(retired_skin_pixels.strong_count(), 1);
    record.refresh_settings(&alice, &settings, now);
    assert_eq!(record.ready.as_ref().unwrap().cape.as_ref().unwrap().location, cape);
    let bob = Identity::new(2, "Bob".into());
    std::fs::write(root.path().join("Bob-cape.png"), png(32, 6)).unwrap();
    let LoadResult::Textures(mut unrelated) = load(&mut resolver, &revoked, &bob) else {
        panic!("unrelated local Cape");
    };
    assert_eq!(settings.revalidate(&mut unrelated), [false; 3]);

    let LoadResult::Textures(recovered) = load(&mut resolver, &config, &alice) else {
        panic!("trusted textures recovered");
    };
    record.ready.as_mut().unwrap().merge(recovered);
    let ready = record.ready.as_ref().unwrap();
    assert_ne!(ready.skin.as_ref().unwrap().location, old_skin);
    assert!(ready.elytra.as_ref().is_some());
    assert_eq!(ready.cape.as_ref().unwrap().location, cape);
    assert_eq!(fixture.join().unwrap().len(), 6);
}

#[test]
fn review_fix_redirect_destination_revocation_retires_cached_texture() {
    use crate::test_suite::{http_fixture, trust_local};
    use std::io::{Cursor, Write};
    let mut png = Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(64, 64, image::Rgba([55, 90, 120, 255]))
        .write_to(&mut png, image::ImageFormat::Png).unwrap();
    let body = png.into_inner();
    let (end, image) = http_fixture::Server::start(1, move |_, stream| {
        assert!(http_fixture::request(stream).starts_with("GET /skin.png "));
        write!(stream, "HTTP/1.1 200 OK\r\nCache-Control: max-age=600\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
        stream.write_all(&body).unwrap();
    });
    let (start, redirect) = http_fixture::Server::start(1, move |_, stream| {
        assert!(http_fixture::request(stream).starts_with("GET /start.png "));
        write!(stream, "HTTP/1.1 302 Found\r\nLocation: http://{end}/skin.png\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    });
    let root = crate::test_suite::tempfile::tempdir().unwrap();
    let mut config = Config::parse(&format!(r#"{{"loadlist":[{{"name":"L","type":"Legacy","skin":"http://{start}/start.png"}}]}}"#)).unwrap();
    trust_local(&mut config, start);
    trust_local(&mut config, end);
    let new_resolver = || Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let identity = Identity::new(42, "Alice".into());
    let LoadResult::Textures(network) = load(&mut new_resolver(), &config, &identity) else {
        panic!("trusted redirect");
    };
    redirect.join().unwrap();
    image.join().unwrap();
    let LoadResult::Textures(mut cache) = load(&mut new_resolver(), &config, &identity) else {
        panic!("fresh disk HTTP cache");
    };
    assert_eq!(cache.skin.as_ref().unwrap().location, network.skin.as_ref().unwrap().location);
    config.horizon_security.trusted_hosts.pop();
    let policy = Policy::for_config(&config);
    assert!(policy.validate(&format!("http://{start}/start.png"), crate::security::Purpose::Provider).is_ok());
    assert_eq!(Settings::new(1, &config).revalidate(&mut cache), [true, false, false]);
    assert!(cache.skin.as_ref().is_none());
}

#[test]
fn compat10_download_failures_fall_through_with_siblings_and_recover() {
    use crate::test_suite::network_tests::responses;
    use std::io::Cursor;
    let png = |height, color| {
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            64,
            height,
            image::Rgba(color),
        ))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
        out.into_inner()
    };
    let skin = png(64, [17, 23, 35, 255]);
    let cape = png(32, [75, 41, 13, 255]);
    let wing = png(32, [41, 13, 75, 255]);
    let later = png(64, [203, 88, 99, 255]);
    for (status, body) in [
        ("404 Not Found", vec![]),
        ("503 Unavailable", vec![]),
        ("200 OK", vec![]),
        ("200 OK", b"<html>Invalid</html>".to_vec()),
        ("200 OK", skin[..35].to_vec()),
    ] {
        let dir = crate::test_suite::tempfile::tempdir().unwrap();
        let (addr, fixture) = responses(
            std::iter::repeat_n(
                (status, body),
                if status.starts_with("503") { 2 } else { 1 },
            )
            .chain([
                ("200 OK", cape.clone()),
                ("200 OK", wing.clone()),
                ("200 OK", skin.clone()),
            ])
            .collect(),
        );
        let mut c = Config::parse(&format!(
            r#"{{"enableLocalProfileCache":true,"loadlist":[{{"type":"ElyByAPI","root":"./"}},{{"type":"Legacy","skin":"http://{addr}/second.png"}}]}}"#
        ))
        .unwrap();
        crate::test_suite::trust_local(&mut c, addr);
        std::fs::write(
            dir.path().join("Alice"),
            format!(
                r#"{{"SKIN":{{"url":"http://{addr}/bad.png"}},"CAPE":{{"url":"http://{addr}/cape.png"}},"ELYTRA":{{"url":"http://{addr}/wing.png"}}}}"#
            ),
        )
        .unwrap();
        let mut resolver =
            Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let id = Identity::new(1, "Alice".into());
        let LoadResult::Textures(ready) = load(&mut resolver, &c, &id) else {
            panic!("expected usable siblings and fallback for {status}");
        };
        assert_eq!(
            &ready.skin.as_ref().expect("fallback Skin").rgba[..4],
            &[17, 23, 35, 255]
        );
        assert_eq!(&ready.cape.as_ref().unwrap().rgba[..4], &[75, 41, 13, 255]);
        assert_eq!(
            &ready.elytra.as_ref().unwrap().rgba[..4],
            &[41, 13, 75, 255]
        );
        assert!(!dir.path().join("ProfileCache").exists());
        let paths = fixture.join().unwrap();
        assert!(paths.last().unwrap().starts_with("GET /second.png "));
        std::fs::write(dir.path().join("recovered.png"), &later).unwrap();
        std::fs::write(
            dir.path().join("Alice"),
            br#"{"SKIN":{"url":"recovered.png"}}"#,
        )
        .unwrap();
        let LoadResult::Textures(ready) = load(&mut resolver, &c, &id) else {
            panic!("failed selection must not prevent retry");
        };
        assert_eq!(&ready.skin.as_ref().unwrap().rgba[..4], &[203, 88, 99, 255]);
    }
}

fn solid_png(color: u8, height: u32) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(64, height, image::Rgba([color, 75, 112, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

#[test]
fn stage1_legacy_model_contract_preserves_explicit_models_and_local_skin_auto() {
    let dir = crate::test_suite::tempfile::tempdir().unwrap();
    // Uniform non-black RGB makes the profile's unused arm region classify as Slim.
    let image = solid_png(45, 64);
    assert!(crate::texture::slim(
        &crate::texture::decode(&image).unwrap()
    ));
    let identity = Identity::new(42, "Alice".into());
    let resolve = |config: &Config| {
        let mut resolver =
            Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let LoadResult::Textures(ready) = load(&mut resolver, config, &identity) else {
            panic!("expected imported Legacy Skin");
        };
        assert!(ready.skin.as_ref().is_some());
        ready.slim
    };
    std::fs::write(dir.path().join("fixture.png"), &image).unwrap();
    use serde_json::json;
    for (value, expected) in [
        (None, true),
        (Some(json!(null)), true),
        (Some(json!("auto")), true),
        (Some(json!("slim")), true),
        (Some(json!("alex")), true),
        (Some(json!("classic")), false),
        (Some(json!("default")), false),
        (Some(json!("steve")), false),
    ] {
        let mut source = json!({"name":"Custom Legacy","type":"Legacy","skin":"fixture.png"});
        if let Some(value) = &value {
            source["model"] = value.clone();
        }
        let cfg = Config::parse(&json!({"loadlist":[source]}).to_string()).unwrap();
        assert_eq!(resolve(&cfg), expected, "{value:?}");
        println!("Legacy model {value:?}: Ready.slim={expected}");
    }
    std::fs::create_dir_all(dir.path().join("LocalSkin/skins")).unwrap();
    std::fs::write(dir.path().join("LocalSkin/skins/Alice.png"), image).unwrap();
    let cfg = Config::parse(r#"{"loadlist":[{"name":"LocalSkin","type":"Legacy"}]}"#).unwrap();
    assert!(resolve(&cfg));
}

#[test]
fn stage1_partial_disk_restore_distinguishes_unavailable_absent_bad_png_and_refused() {
    use crate::test_suite::{
        http_fixture::{Server, request},
        tempfile, trust_local,
    };
    use std::{io::ErrorKind, net::TcpListener};

    for (case, status, recover) in [
        ("outage", "503 Service Unavailable", true),
        ("missing", "404 Not Found", false),
        ("empty", "204 No Content", false),
        ("bad-png", "200 OK", true),
        ("refused", "307 Temporary Redirect", false),
    ] {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("cape.png"), solid_png(63, 32)).unwrap();
        std::fs::write(root.path().join("elytra.png"), solid_png(93, 32)).unwrap();
        let denied = TcpListener::bind("127.0.0.1:0").unwrap();
        let refused = format!(
            "307 Temporary Redirect\r\nLocation: http://{}/denied",
            denied.local_addr().unwrap()
        );
        let (send, recv) = std::sync::mpsc::channel();
        let (addr, fixture) = Server::start(
            if matches!(case, "outage" | "bad-png") {
                4
            } else {
                3
            },
            move |i, stream| {
                let raw = request(stream);
                let expected = match (i, case) {
                    (1, _) => "/skin.png",
                    (3, "bad-png") => "/bad.png",
                    _ => "/Alice",
                };
                assert!(
                    raw.starts_with(&format!("GET {expected} ")),
                    "{case}: {raw}"
                );
                match (i, case) {
                    (0, _) | (2, "bad-png") => {
                        let addr = recv.recv().unwrap();
                        let path = if i == 0 { "skin.png" } else { "bad.png" };
                        reply(
                            stream,
                            "200 OK\r\nCache-Control: no-store",
                            format!(r#"{{"SKIN":{{"url":"http://{addr}/{path}"}}}}"#).as_bytes(),
                        );
                    }
                    (1, _) => reply(
                        stream,
                        "200 OK\r\nCache-Control: max-age=600",
                        &solid_png(37, 64),
                    ),
                    (3, "bad-png") => reply(stream, "200 OK", b"not a PNG"),
                    (_, "refused") => reply(stream, &refused, &[]),
                    _ => reply(stream, status, &[]),
                }
                raw
            },
        );
        send.send(addr).unwrap();
        send.send(addr).unwrap();
        let mut cfg = Config::parse(&format!(
            r#"{{"enableLocalProfileCache":true,"cacheExpiry":0,"loadlist":[
            {{"name":"A","type":"ElyByAPI","root":"http://{addr}/"}},
            {{"name":"B","type":"Legacy","cape":"cape.png","elytra":"elytra.png"}}
        ]}}"#
        ))
        .unwrap();
        trust_local(&mut cfg, addr);
        let identity = Identity::new(42, "Alice".into());
        let open = || Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let LoadResult::Textures(mut ready) = load(&mut open(), &cfg, &identity) else {
            panic!("seeded Ready")
        };
        assert_eq!(ready.skin.as_ref().unwrap().rgba[0], 37);
        let snapshot = std::fs::read_dir(root.path().join("ProfileCache"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let before = std::fs::read(&snapshot).unwrap();
        let stored: serde_json::Value = serde_json::from_slice(&before).unwrap();
        assert_eq!(
            stored["origins"][0]["profile_proofs"][0]["Verified"]["version"],
            1
        );
        assert_eq!(
            stored["origins"][1]["profile_proofs"],
            serde_json::json!([])
        );
        assert_eq!(
            stored["origins"][2]["profile_proofs"],
            serde_json::json!([])
        );
        let LoadResult::Textures(update) = load(&mut open(), &cfg, &identity) else {
            panic!("{case}: no update")
        };
        assert_eq!(
            update.skin.as_ref().is_some(),
            recover,
            "{case}: unexpected disk fallback"
        );
        assert_eq!(!update.rejections[0].is_empty(), case == "refused");
        ready.merge(update);
        assert_eq!(
            ready.skin.as_ref().is_some(),
            recover,
            "{case}: visible Skin"
        );
        assert_eq!(ready.cape.as_ref().unwrap().rgba[0], 63);
        assert_eq!(ready.elytra.as_ref().unwrap().rgba[0], 93);
        if matches!(case, "outage" | "bad-png" | "refused") {
            assert_eq!(std::fs::read(snapshot).unwrap(), before);
        }
        let requests = fixture.join().unwrap();
        denied.set_nonblocking(true).unwrap();
        assert_eq!(denied.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
        println!(
            "{case}: {requests:?}, Ready skin={}, cape=true, elytra=true",
            ready.skin.as_ref().is_some()
        );
    }
}

fn reply(stream: &mut std::net::TcpStream, extra: &str, body: &[u8]) {
    use std::io::Write;
    write!(
        stream,
        "HTTP/1.1 {extra}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
}

#[test]
fn compat10_texture_timeout_falls_through_without_clearing_unrelated_slots() {
    use crate::test_suite::http_fixture::{Server, request};
    use std::io::Read;
    let (addr, fixture) = Server::start(2, |_, stream| {
        let input = request(stream);
        assert!(input.starts_with("GET /slow.png "));
        // 等待客户端超时并关闭连接，不用 sleep 构造故障。
        assert_eq!(stream.read(&mut [0_u8]).unwrap(), 0);
    });
    let d = crate::test_suite::tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("Alex"),
        format!(r#"{{"SKIN":{{"url":"http://{addr}/slow.png"}},"CAPE":{{"url":"cape.png"}}}}"#),
    )
    .unwrap();
    std::fs::write(d.path().join("cape.png"), solid_png(93, 32)).unwrap();
    std::fs::write(d.path().join("fallback.png"), solid_png(108, 64)).unwrap();
    let mut c = Config::parse(
        r#"{"loadlist":[{"type":"ElyByAPI","root":"./"},{"type":"Legacy","skin":"fallback.png"}]}"#,
    )
    .unwrap();
    crate::test_suite::trust_local(&mut c, addr);
    let mut r = Resolver::new(d.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    r.test_timeout(Duration::from_millis(300));
    let LoadResult::Textures(ready) = load(&mut r, &c, &Identity::new(1, "Alex".into())) else {
        panic!("timeout must not prevent rendering valid siblings and fallback");
    };
    assert_eq!(ready.skin.as_ref().unwrap().rgba[0], 108);
    assert_eq!(ready.cape.as_ref().unwrap().rgba[0], 93);
    assert!(matches!(ready.elytra, Change::Clear));
    assert!(ready.failures.iter().all(Option::is_none));
    assert_eq!(fixture.join().unwrap().len(), 2);
}

#[test]
fn compat10_remote_body_failure_then_conditional_and_forced_cache_recovery() {
    use crate::test_suite::http_fixture::{Server, request};
    let skin = solid_png(136, 64);
    let (addr, fixture) = Server::start(4, move |index, stream| {
        let input = request(stream).to_ascii_lowercase();
        assert!(input.starts_with("get /skin.png "));
        let tag = input.contains("if-none-match: a");
        assert_eq!(tag, index == 2, "{input}");
        match index {
            0 => reply(stream, "200 OK\r\nETag: corrupt", &skin[..35]),
            1 => reply(
                stream,
                "200 OK\r\nCache-Control: no-cache\r\nETag: a",
                &skin,
            ),
            2 => reply(stream, "304 Not Modified", &[]),
            _ => reply(stream, "200 OK", &skin),
        }
    });
    let dir = crate::test_suite::tempfile::tempdir().unwrap();
    let mut c = Config::parse(&format!(
        r#"{{"cacheExpiry":0,"loadlist":[{{"type":"Legacy","skin":"http://{addr}/skin.png"}}]}}"#
    ))
    .unwrap();
    crate::test_suite::trust_local(&mut c, addr);
    let mut r = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let id = Identity::new(1, "Alex".into());
    assert!(matches!(
        load(&mut r, &c, &id),
        LoadResult::ProfileFailure(_)
    ));
    let texture = |reply: LoadResult<Ready>| {
        let LoadResult::Textures(ready) = reply else {
            panic!("expected texture")
        };
        ready.skin.into_texture().unwrap().rgba
    };
    let fresh = texture(load(&mut r, &c, &id));
    let renewed = texture(load(&mut r.fork(), &c, &id));
    assert_eq!(fresh[0], 136);
    assert!(Arc::ptr_eq(&fresh, &renewed));
    c.force_disable_cache = true;
    assert!(Arc::ptr_eq(&fresh, &texture(load(&mut r, &c, &id))));
    assert_eq!(fixture.join().unwrap().len(), 4);
}

#[test]
fn compat10_same_url_does_not_cross_feed_skin_cape_or_elytra_processing() {
    use crate::test_suite::http_fixture::{Server, request};
    let mut data = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_fn(64, 64, |_, y| image::Rgba([y as u8, 23, 31, 255]))
        .write_to(&mut data, image::ImageFormat::Png)
        .unwrap();
    let (addr, fixture) = Server::start(2, move |index, stream| {
        let input = request(stream);
        if index == 0 {
            assert!(input.starts_with("GET /same.png "));
            reply(stream, "200 OK", data.get_ref());
        } else {
            assert!(input.starts_with("GET /same.png.mcmeta "));
            reply(stream, "404 Not Found", &[]);
        }
    });
    let d = crate::test_suite::tempfile::tempdir().unwrap();
    let url = format!("http://{addr}/same.png");
    let mut c = Config::parse(&format!(
        r#"{{"loadlist":[{{"type":"Legacy","skin":"{url}","cape":"{url}","elytra":"{url}"}}]}}"#
    ))
    .unwrap();
    crate::test_suite::trust_local(&mut c, addr);
    let mut r = Resolver::new(d.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let LoadResult::Textures(ready) = load(&mut r, &c, &Identity::new(1, "Alex".into())) else {
        panic!("one URL can be used in different slots");
    };
    let skin = ready.skin.as_ref().unwrap();
    let cape = ready.cape.as_ref().unwrap();
    let elytra = ready.elytra.as_ref().unwrap();
    let row = 31 * 64 * 4;
    assert_eq!(
        (skin.rgba[row], cape.rgba[row], elytra.rgba[row]),
        (31, 63, 63)
    );
    assert_ne!(skin.location, cape.location);
    assert_ne!(cape.location, elytra.location);
    let cape_hd = cape.hd.as_ref().unwrap();
    let elytra_hd = elytra.hd.as_ref().unwrap();
    assert_eq!((cape_hd.width, cape_hd.height), (64, 64));
    assert_eq!((elytra_hd.width, elytra_hd.height), (64, 64));
    assert!(!Arc::ptr_eq(cape_hd, elytra_hd));
    assert!(cape.animation.is_none() && elytra.animation.is_none());
    fixture.join().unwrap();
}

#[test]
fn compat10_parallel_provider_finishing_first_cannot_overtake_priority_or_start_next_window() {
    use crate::test_suite::http_fixture::{Server, request};
    let root = crate::test_suite::tempfile::tempdir().unwrap();
    let (low_finished_tx, low_finished) = mpsc::channel();
    let (high_addr_tx, high_addr) = mpsc::sync_channel(1);
    let first_skin = solid_png(23, 64);
    let first_cape = solid_png(71, 32);
    let (first, a) = Server::start(3, move |index, stream| {
        let input = request(stream);
        match index {
            0 => {
                let address = high_addr.recv().unwrap();
                low_finished
                    .recv_timeout(Duration::from_secs(3))
                    .expect("second Provider must run before first completes");
                let profile = format!(
                    r#"{{"SKIN":{{"url":"http://{address}/high.png"}},"CAPE":{{"url":"http://{address}/cape.png"}}}}"#
                );
                reply(stream, "200 OK", profile.as_bytes());
            }
            1 => {
                assert!(input.starts_with("GET /high.png "));
                reply(stream, "200 OK", &first_skin);
            }
            _ => {
                assert!(input.starts_with("GET /cape.png "));
                reply(stream, "200 OK", &first_cape);
            }
        }
        input
    });
    high_addr_tx.send(first).unwrap();
    let (second, b) = Server::start(1, move |_, stream| {
        let input = request(stream);
        reply(
            stream,
            "200 OK",
            format!(r#"{{"SKIN":{{"url":"http://{first}/low.png"}}}}"#).as_bytes(),
        );
        low_finished_tx.send(()).unwrap();
        input
    });
    let third = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    third.set_nonblocking(true).unwrap();
    let third_addr = third.local_addr().unwrap();
    let mut config = Config::parse(&format!(
        r#"{{"threadPoolSize":2,"loadlist":[
        {{"type":"ElyByAPI","root":"http://{first}/"}},
        {{"type":"ElyByAPI","root":"http://{second}/"}},
        {{"type":"ElyByAPI","root":"http://{third_addr}/"}}
        ]}}"#
    ))
    .unwrap();
    for address in [first, second, third_addr] {
        crate::test_suite::trust_local(&mut config, address);
    }
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let LoadResult::Textures(ready) =
        load(&mut resolver, &config, &Identity::new(1, "Alex".into()))
    else {
        panic!("expected higher priority textures")
    };
    assert_eq!(ready.skin.as_ref().unwrap().rgba[0], 23);
    assert_eq!(ready.cape.as_ref().unwrap().rgba[0], 71);
    assert_eq!(a.join().unwrap().len(), 3);
    assert_eq!(b.join().unwrap().len(), 1);
    assert_eq!(
        third.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn compat8_skull_continues_past_cape_without_changing_player_cache() {
    let dir = crate::test_suite::tempfile::tempdir().unwrap();
    let image = image::RgbaImage::from_pixel(64, 64, image::Rgba([31, 73, 112, 255]));
    image.save(dir.path().join("skin.png")).unwrap();
    image::imageops::crop_imm(&image, 0, 0, 64, 32)
        .to_image()
        .save(dir.path().join("cape.png"))
        .unwrap();
    let c = Config::parse(r#"{"forceLoadAllTextures":false,"enableLocalProfileCache":true,"loadlist":[{"type":"Legacy","cape":"cape.png"},{"type":"Legacy","skin":"skin.png"}]}"#).unwrap();
    let mut r = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    for head in [false, true, false, true] {
        let mut id = Identity::new(42, "Alex".into());
        id.head = head;
        id.player = !head;
        let LoadResult::Textures(ready) = load(&mut r, &c, &id) else {
            panic!("expected a profile")
        };
        assert_eq!(ready.skin.as_ref().is_some(), head);
    }
    assert_eq!(
        std::fs::read_dir(dir.path().join("ProfileCache"))
            .unwrap()
            .count(),
        2
    );
}

#[test]
fn departing_or_superseded_targets_cannot_receive_their_old_worker_results() {
    let now = Instant::now();
    let pending = || Record {
        ready: None,
        pending: true,
        last: now,
        generation: 4,
        ticket: 9,
        failure: None,
        seen: now,
        uuid_retry_after: Duration::ZERO,
        task: None,
    };
    let mut a = Identity::new(1, "A".into());
    a.player = true;
    let mut b = a.clone();
    b.uuid = 2;
    b.name = "B".into();
    let mut records = HashMap::from([(a.clone(), pending()), (b.clone(), pending())]);
    let mut updated_a = a.clone();
    updated_a.revision += 1;
    retain_current_players(&mut records, &[updated_a.clone(), b.clone()]);
    assert!(records.get(&a).is_none());
    assert!(records[&b].accepts(&b, 4, 9, b.epoch));
    records.insert(updated_a.clone(), pending());
    retain_current_players(&mut records, std::slice::from_ref(&b));
    assert!(records.get(&updated_a).is_none());
    assert!(!records[&b].accepts(&b, 4, 9, b.epoch.wrapping_add(1)));
}

#[test]
fn uuid_only_repeated_draws_share_pending_request_and_retry_after_network_timeout() {
    let start = Instant::now();
    let mut id = Identity::new(1, String::new());
    id.head = true;
    let mut record = Record {
        ready: None,
        pending: false,
        last: start,
        generation: 4,
        ticket: 9,
        failure: None,
        seen: start,
        uuid_retry_after: Duration::ZERO,
        task: None,
    };
    assert!(record.due(start, 1, id.uuid_only_head()));
    record.pending = true;
    for n in 0..60 {
        let frame = start + Duration::from_millis(n * 17);
        assert!(!record.due(frame, 1, id.uuid_only_head()));
    }
    assert!(record.accepts(&id, 4, 9, id.epoch));
    assert!(!record.accepts(&id, 4, 9, id.epoch.wrapping_add(1)));
    assert!(!record.accepts(&id, 5, 9, id.epoch));
    assert!(!record.accepts(&id, 4, 10, id.epoch));
    record.pending = false;
    let timeout = LoadResult::NetworkFailure("test timeout".into());
    record.uuid_retry_after = uuid_retry_after(&timeout, 1);
    assert!(!record.due(start + Duration::from_secs(29), 1, true));
    assert!(record.due(start + Duration::from_secs(30), 1, true));
    assert!(!record.accepts(&id, 4, 9, id.epoch));
    record.uuid_retry_after = uuid_retry_after(&LoadResult::NoTextures, 1);
    assert!(!record.due(start + Duration::from_secs(299), 1, true));
    assert!(record.due(start + Duration::from_secs(300), 1, true));
}

#[test]
fn skull_refresh_reuses_ready_results_until_expiry_when_enabled() {
    let start = Instant::now();
    let mut ready = Ready::empty(1, 60);
    ready.skin = Change::Set(Texture {
        location: "fixture".into(),
        rgba: Arc::new(Vec::new()),
        hd: None,
        animation: None,
        elytra_pixels: false,
    });
    let mut record = Record {
        ready: Some(ready),
        pending: false,
        last: start,
        generation: 7,
        ticket: 9,
        failure: None,
        seen: start,
        uuid_retry_after: Duration::from_secs(60),
        task: None,
    };
    let scheduled =
        |r: &Record, update, now| !r.keep_head_until_evicted(true, update) && r.due(now, 60, true);
    assert!(!scheduled(&record, false, start + Duration::from_secs(600)));
    assert!(!scheduled(&record, true, start + Duration::from_secs(59)));
    assert!(scheduled(&record, true, start + Duration::from_secs(60)));
    record.pending = true;
    assert!(!scheduled(&record, true, start + Duration::from_secs(90)));
    record.pending = false;
    record.ticket = 0;
    assert!(scheduled(&record, false, start + Duration::from_secs(600)));
}

#[test]
fn departed_animation_remains_live_only_when_shared_by_a_current_player() {
    let first = Identity { player: true, ..Identity::new(7, "Alex".into()) };
    let second = Identity { player: true, ..Identity::new(8, "Steve".into()) };
    let clip = Arc::new(crate::texture::cape_animation::Animation::from_sheet(
        image::RgbaImage::new(64, 64), br#"{"animation":{}}"#,
    ).unwrap());
    let record = |id| {
        let mut ready = Ready::empty(id, 30);
        ready.cape = Change::Set(Texture {
            location: "cape".into(), rgba: Arc::new(Vec::new()), hd: None,
            animation: Some(clip.clone()), elytra_pixels: false,
        });
        let now = Instant::now();
        Record { ready: Some(ready), pending: false, last: now, generation: 1,
            ticket: 1, failure: None, seen: now, uuid_retry_after: Duration::ZERO, task: None }
    };
    let mut records = HashMap::from([(first.clone(), record(7)), (second.clone(), record(8))]);
    retain_current_players(&mut records, std::slice::from_ref(&second));
    assert!(animation_locations(&records, first.epoch).contains("cape"));
    assert!(current_texture_locations(&records, first.epoch, "cape"));
    assert!(animation_locations(&records, first.epoch.wrapping_add(1)).is_empty());
    assert!(!current_texture_locations(&records, first.epoch.wrapping_add(1), "cape"));
    retain_current_players(&mut records, &[]);
    assert!(animation_locations(&records, first.epoch).is_empty());
    assert!(!current_texture_locations(&records, first.epoch, "cape"));
    assert_eq!(Arc::strong_count(&clip), 1);
}

#[test]
fn leave_rejoin_discards_completed_worker_payload_and_skips_queued_work() {
    let mut identity = Identity::new(7, "Alex".into());
    identity.player = true;
    let old = Arc::new(AtomicBool::new(false));
    let current = Arc::new(AtomicBool::new(false));
    let job = |ticket, cancelled| Job {
        identity: identity.clone(),
        generation: 2,
        ticket,
        cancelled,
    };
    let record = |ticket, task| Record {
        ready: None,
        pending: true,
        last: Instant::now(),
        generation: 2,
        ticket,
        failure: None,
        seen: Instant::now(),
        uuid_retry_after: Duration::ZERO,
        task: Some(task),
    };
    let mut records = HashMap::from([(identity.clone(), record(1, old.clone()))]);
    let pixels = Arc::new(vec![0u8; 512 * 512 * 4]);
    let weak = Arc::downgrade(&pixels);
    let old_job = job(1, old.clone());
    let (decoded, wait_decoded) = mpsc::sync_channel(0);
    let (retired, wait_retired) = mpsc::sync_channel(0);
    std::thread::scope(|scope| {
        let worker = scope.spawn(move || old_job.run(move || {
            decoded.send(()).unwrap();
            wait_retired.recv().unwrap();
            pixels
        }));
        wait_decoded.recv().unwrap();
        retain_current_players(&mut records, &[]);
        records.insert(identity.clone(), record(2, current.clone()));
        retired.send(()).unwrap();
        assert!(worker.join().unwrap().is_none());
    });
    assert!(weak.upgrade().is_none());
    assert_eq!(job(1, old).run(|| panic!("retired job ran")), None::<()>);
    assert_eq!(job(2, current).run(|| 2), Some(2));
    assert!(!records[&identity].accepts(&identity, 2, 1, identity.epoch));
    assert!(records[&identity].accepts(&identity, 2, 2, identity.epoch));
}

#[test]
fn rejected_server_property_falls_back_without_clearing_unknown_slots() {
    let dir = crate::test_suite::tempfile::tempdir().unwrap();
    image::RgbaImage::from_pixel(64, 64, image::Rgba([30, 60, 90, 255]))
        .save(dir.path().join("Alice.png"))
        .unwrap();
    let mut resolver = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let config = Config::parse(r#"{"loadlist":[{"name":"Server","type":"GameProfile"},{"name":"Local","type":"Legacy","skin":"{USERNAME}.png"}]}"#).unwrap();
    let mut id = Identity::new(1, "Alice".into());
    id.player = true;
    for (payload, signature) in [
        (
            r#"{"textures":{"SKIN":{"url":"https://textures.minecraft.net/texture/rejected"}}}"#,
            Some("not base64".to_owned()),
        ),
        (
            r#"{"textures":{"SKIN":{"url":"http://127.0.0.1/private"}}}"#,
            None,
        ),
        (r#"{"textures":null}"#, None),
    ] {
        id.texture_property = Some(STANDARD.encode(payload));
        id.texture_signature = signature;
        match load(&mut resolver, &config, &id) {
            LoadResult::Textures(ready) => {
                assert_eq!(&ready.skin.as_ref().unwrap().rgba[..4], &[30, 60, 90, 255]);
                assert!(matches!(ready.cape, Change::Keep));
                assert!(matches!(ready.elytra, Change::Keep));
            }
            _ => panic!("must use trusted local fallback"),
        }
    }
    std::fs::remove_file(dir.path().join("Alice.png")).unwrap();
    assert!(matches!(
        load(&mut resolver, &config, &id),
        LoadResult::ProfileFailure(_)
    ));
    id.texture_property = None;
    assert!(matches!(
        load(&mut resolver, &config, &id),
        LoadResult::NoTextures
    ));
}

#[test]
fn remote_cape_sidecar_uses_trusted_http_and_reuses_cached_animation() {
    let dir = crate::test_suite::tempfile::tempdir().unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(64, 64, |_, y| {
        image::Rgba([if y < 32 { 17 } else { 91 }, 0, 0, 255])
    }))
    .write_to(&mut png, image::ImageFormat::Png)
    .unwrap();
    let mut horizontal_png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(128, 32, |x, _| {
        image::Rgba([if x < 64 { 17 } else { 91 }, 0, 0, 255])
    }))
    .write_to(&mut horizontal_png, image::ImageFormat::Png)
    .unwrap();
    for (image, metadata) in [
        (&png, Some(br#"{"animation":{"frames":[1,0],"frametime":2}}"#.as_slice())),
        (&horizontal_png, Some(br#"{"animation":{"width":64,"height":32,"frames":[1,0],"frametime":2}}"#.as_slice())),
        (&png, None),
    ] {
        let replies = match metadata {
            Some(data) => ("200 OK", data.to_vec()),
            None => (
                "200 OK",
                vec![b'a'; texture::cape_animation::MAX_METADATA + 1],
            ),
        };
        let (address, requests) = crate::test_suite::network_tests::responses(vec![
            ("200 OK", image.get_ref().clone()),
            replies,
        ]);
        let mut config = Config::parse(&format!(r#"{{"loadlist":[{{"name":"Test","type":"Legacy","cape":"http://{address}/{{USERNAME}}.png?key=fixture"}}]}}"#)).unwrap();
        crate::test_suite::trust_local(&mut config, address);
        let mut resolver =
            Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let identity = Identity::new(1, "Alice".into());
        let LoadResult::Textures(ready) = load(&mut resolver, &config, &identity) else {
            panic!("cape should resolve even on metadata failure");
        };
        let paths = requests.join().unwrap();
        assert!(paths[0].starts_with("GET /Alice.png?key=fixture HTTP/1.1"));
        assert!(paths[1].starts_with("GET /Alice.png.mcmeta?key=fixture HTTP/1.1"));
        let cape = ready.cape.as_ref().unwrap();
        if let Some(clip) = &cape.animation {
            assert!(metadata.is_some());
            assert_eq!(clip.pixels(clip.sample(0))[0], 91);
            assert_eq!(clip.pixels(clip.sample(2))[0], 17);
            let LoadResult::Textures(repeat) = load(&mut resolver, &config, &identity) else {
                panic!("HTTP cache should work after fixture server shuts down");
            };
            assert!(Arc::ptr_eq(
                clip,
                repeat.cape.as_ref().unwrap().animation.as_ref().unwrap()
            ));
        } else {
            assert!(metadata.is_none());
            assert_eq!(cape.rgba[0], 17);
        }
    }
}

#[test]
fn round3_provider_document_revocation_preserves_independent_cape() {
    use crate::test_suite::{http_fixture::{Server, request}, trust_local};
    use std::io::Write;
    let image = solid_png(42, 64);
    let (image_host, texture) = Server::start(1, move |_, stream| {
        assert!(request(stream).starts_with("GET /skin.png "));
        reply(stream, "200 OK", &image);
    });
    let (profile_host, profile) = Server::start(1, move |_, stream| {
        assert!(request(stream).starts_with("GET /Alex "));
        reply(stream, "200 OK", format!(r#"{{"SKIN":{{"url":"http://{image_host}/skin.png"}}}}"#).as_bytes());
    });
    let (root_host, entry) = Server::start(1, move |_, stream| {
        assert!(request(stream).starts_with("GET /Alex "));
        write!(stream, "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{profile_host}/Alex\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    });
    let root = crate::test_suite::tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("cape.png"), solid_png(63, 32)).unwrap();
    let mut cfg = Config::parse(&format!(r#"{{"enableLocalProfileCache":true,"loadlist":[
        {{"name":"A","type":"ElyByAPI","root":"http://{root_host}/"}},
        {{"name":"B","type":"Legacy","cape":"cape.png"}}
    ]}}"#)).unwrap();
    for addr in [root_host, image_host, profile_host] { trust_local(&mut cfg, addr); }
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let LoadResult::Textures(mut ready) = load(&mut resolver, &cfg, &Identity::new(91, "Alex".into())) else {
        panic!("expected Skin and Cape");
    };
    assert_eq!(ready.skin.as_ref().unwrap().rgba[0], 42);
    assert_eq!(ready.cape.as_ref().unwrap().rgba[0], 63);
    entry.join().unwrap();
    profile.join().unwrap();
    texture.join().unwrap();
    let path = std::fs::read_dir(root.path().join("ProfileCache")).unwrap()
        .next().unwrap().unwrap().path();
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(saved["origins"][0]["profile_proofs"][0]["Verified"]["route"][1]["url"],
               format!("http://{profile_host}"));
    assert_eq!(saved["origins"][0]["profile_proofs"][0]["Verified"]["version"], 1);
    assert_eq!(saved["origins"][1]["profile_proofs"], serde_json::json!([]));
    let mut fresh = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let LoadResult::Textures(restored) = load(&mut fresh, &cfg, &Identity::new(91, "Alex".into())) else {
        panic!("expected offline cache recovery");
    };
    assert_eq!(restored.skin.as_ref().unwrap().location, ready.skin.as_ref().unwrap().location);
    ready = restored;
    cfg.horizon_security.trusted_hosts.retain(|trust| !trust.ports.contains(&profile_host.port()));
    assert_eq!(Settings::new(1, &cfg).revalidate(&mut ready), [true, false, false]);
    assert!(ready.skin.as_ref().is_none());
    assert_eq!(ready.cape.as_ref().unwrap().rgba[0], 63);
}

#[test]
fn round3_sidecar_only_revocation_reverts_to_static() {
    use crate::test_suite::{http_fixture::{Server, request}, trust_local};
    use std::io::Write;
    fn first_pixel(x: u32, y: u32) -> [u8; 4] {
        [20 + x as u8, 30 + y as u8, 40, 128 + ((x + y) % 128) as u8]
    }
    let (metadata, endpoint) = Server::start(6, |index, stream| {
        assert!(request(stream).starts_with(if matches!(index, 0 | 2 | 3) { "GET /cape " } else { "GET /wing " }));
        if index < 2 {
            reply(stream, "200 OK", br#"{"animation":{"frames":[1,0]}}"#);
        } else {
            reply(stream, "503 Service Unavailable", &[]);
        }
    });
    let (textures, png) = Server::start(14, move |index, stream| {
        let data = request(stream);
        if data.starts_with("GET /cape.png ") || data.starts_with("GET /wing.png ") {
            let sheet = image::RgbaImage::from_fn(128, 128, |x, y| image::Rgba(
                if y < 64 { first_pixel(x,y) } else { [245, 180, 32, 255] }
            ));
            let mut bytes = std::io::Cursor::new(Vec::new());
            sheet.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
            reply(stream, "200 OK", bytes.get_ref());
        } else {
            let name = if data.starts_with("GET /cape.png.mcmeta ") { "cape" } else {
                assert!(data.starts_with("GET /wing.png.mcmeta "));
                "wing"
            };
            if index < 10 {
                write!(stream, "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{metadata}/{name}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            } else {
                reply(stream, "404 Not Found", &[]);
            }
        }
    });
    let root = crate::test_suite::tempfile::tempdir().unwrap();
    let mut cfg = Config::parse(&format!(r#"{{"forceDisableCache":true,"loadlist":[
        {{"name":"L","type":"Legacy","cape":"http://{textures}/cape.png","elytra":"http://{textures}/wing.png"}}
    ]}}"#)).unwrap();
    for address in [textures, metadata] { trust_local(&mut cfg, address); }
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let LoadResult::Textures(mut ready) = load(&mut resolver, &cfg, &Identity::new(101, "Alex".into())) else {
        panic!("expected animated Cape and Elytra");
    };
    for slot in [&ready.cape, &ready.elytra] {
        assert!(slot.as_ref().unwrap().animation.is_some());
    }
    let LoadResult::Textures(outage) = load(&mut resolver, &cfg, &Identity::new(101, "Alex".into())) else {
        panic!("PNG success during sidecar outage");
    };
    ready.merge(outage);
    for slot in [&ready.cape, &ready.elytra] {
        assert!(slot.as_ref().unwrap().animation.is_some(), "503 preserves authorized animation");
    }
    endpoint.join().unwrap();
    cfg.horizon_security.trusted_hosts.retain(|trust| !trust.ports.contains(&metadata.port()));
    assert_eq!(Settings::new(1, &cfg).revalidate(&mut ready), [false, true, true]);
    for slot in [&ready.cape, &ready.elytra] {
        let texture = slot.as_ref().unwrap();
        assert!(texture.animation.is_none());
        assert_eq!(&texture.hd.as_ref().unwrap().rgba[..4], &first_pixel(0, 0));
        // The existing compatibility slot uses nearest sampling at pixel centers.
        assert_eq!(texture.rgba[0], first_pixel(1, 1)[0]);
    }
    let static_pixels: Vec<u8> = (0..64)
        .flat_map(|y| (0..128).flat_map(move |x| first_pixel(x, y)))
        .collect();
    let assert_wing_frame = |ready: &Ready| {
        let wing = ready.elytra.as_ref().unwrap();
        let hd = wing.hd.as_ref().unwrap();
        assert_eq!((hd.width, hd.height), (128, 64));
        assert_eq!(hd.rgba.as_slice(), static_pixels.as_slice());
        assert!(wing.animation.is_none());
        assert!(hd.fractional_alpha);
        let in_uv = |x, y| crate::texture::in_elytra_uv(hd.width, hd.height, x, y);
        assert!(in_uv(48, 0) && in_uv(44, 4) && in_uv(91, 43));
        assert!(!in_uv(47, 0) && !in_uv(44, 3) && !in_uv(92, 43) && !in_uv(91, 44));
    };
    assert_wing_frame(&ready);
    let LoadResult::Textures(missing) = load(&mut resolver, &cfg, &Identity::new(101, "Alex".into())) else {
        panic!("trusted PNG remains available after a sidecar 404");
    };
    ready.merge(missing);
    assert_wing_frame(&ready);
    png.join().unwrap();
    cfg.horizon_security.trusted_hosts.clear();
    assert_eq!(Settings::new(2, &cfg).revalidate(&mut ready), [false, true, true]);
    assert!(ready.cape.as_ref().is_none() && ready.elytra.as_ref().is_none());
}

#[test]
fn round3_same_url_rejection_does_not_clear_another_provider() {
    use crate::test_suite::{http_fixture::{Server, request}, trust_local};
    use std::io::Write;
    for (keep, reject) in [("A", "B"), ("B", "A")] {
        let denied_port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let denied = denied_port.local_addr().unwrap();
        let image = solid_png(47, 64);
        let (host, http) = Server::start(6, move |index, stream| {
            let raw = request(stream);
            assert!(raw.starts_with("GET /shared.png "));
            let user_agent = raw.lines().find_map(|line| {
                let (key, value) = line.split_once(':')?;
                key.eq_ignore_ascii_case("User-Agent").then(|| value.trim())
            }).unwrap();
            let expected = if index == 3 || index == 5 { reject } else { keep };
            assert_eq!(user_agent, expected);
            match index {
                0 => reply(stream, "200 OK", &image),
                1 | 2 => reply(stream, "503 Service Unavailable", &[]),
                _ => write!(stream, "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{denied}/blocked.png\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap(),
            }
        });
        let root = crate::test_suite::tempfile::tempdir().unwrap();
        let mut cfg = Config::parse(&format!(r#"{{"forceDisableCache":true,"loadlist":[
            {{"name":"{keep}","type":"Legacy","skin":"http://{host}/shared.png","userAgent":"{keep}"}},
            {{"name":"{reject}","type":"Legacy","skin":"http://{host}/shared.png","userAgent":"{reject}"}}
        ]}}"#)).unwrap();
        trust_local(&mut cfg, host);
        let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let id = Identity::new(101, "Alex".into());
        let LoadResult::Textures(mut ready) = load(&mut resolver, &cfg, &id) else { panic!("initial Skin") };
        let LoadResult::Textures(update) = load(&mut resolver, &cfg, &id) else { panic!("isolated rejection") };
        assert!(matches!(update.skin, Change::Keep));
        ready.merge(update);
        assert_eq!(ready.skin.as_ref().unwrap().rgba[0], 47);
        let LoadResult::Textures(update) = load(&mut resolver, &cfg, &id) else { panic!("both rejections") };
        ready.merge(update);
        assert!(ready.skin.as_ref().is_none());
        http.join().unwrap();
        denied_port.set_nonblocking(true).unwrap();
        assert_eq!(denied_port.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    }
}

#[test]
fn final_fixes_descriptor_reloads_only_retire_its_own_slots_and_old_jobs() {
    use crate::profile::extensions::{DescriptorState, Registry};
    use crate::test_suite::{http_fixture::{Server, request}, trust_local};
    let root = crate::test_suite::tempfile::tempdir().unwrap();
    let dir = root.path().join("ProviderPlugins");
    std::fs::create_dir(&dir).unwrap();
    let descriptor = dir.join("declared.json");
    let schema = br#"{"schema":1,"name":"declared","priority":0,"requestPath":"profiles/{USERNAME}.json","textures":{"skin":"/skin"}}"#;
    std::fs::write(&descriptor, schema).unwrap();
    std::fs::write(root.path().join("cape.png"), solid_png(66, 32)).unwrap();
    let (tx, rx) = mpsc::sync_channel(1);
    let (addr, fixture) = Server::start(2, move |i, stream| {
        let raw = request(stream);
        if i == 0 {
            assert!(raw.starts_with("GET /profiles/Alice.json "));
            let addr = rx.recv().unwrap();
            reply(stream, "200 OK", format!(r#"{{"skin":"http://{addr}/skin.png"}}"#).as_bytes());
        } else {
            assert!(raw.starts_with("GET /skin.png "));
            reply(stream, "200 OK", &solid_png(41, 64));
        }
    });
    tx.send(addr).unwrap();
    let mut config=Config::parse(&format!(r#"{{"enableLocalProfileCache":true,"loadlist":[
        {{"name":"D","type":"provider:declared","root":"http://{addr}/"}},
        {{"name":"Local","type":"Legacy","cape":"cape.png"}}
    ]}}"#)).unwrap();
    trust_local(&mut config, addr);
    let registry = |config| Registry::load(root.path(), config);
    let initial = registry(&config);
    assert!(matches!(initial.state(&config.loadlist[0]), Some(DescriptorState::Valid(_))));
    let valid = Settings::with_registry(0, &config, &initial, None);
    let id = Identity::new(1,"Alice".into());
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let LoadResult::Textures(mut ready) = load(&mut resolver,&config,&id) else { panic!("initial slots") };
    assert_eq!(ready.skin.as_ref().unwrap().rgba[0],41);
    assert_eq!(ready.cape.as_ref().unwrap().rgba[0],66);
    assert_eq!(fixture.join().unwrap().len(),2);

    std::fs::write(&descriptor, b"{bad json").unwrap();
    let invalid = registry(&config);
    assert_eq!(invalid.state(&config.loadlist[0]),Some(DescriptorState::Invalid));
    let transient = Settings::with_registry(1,&config,&invalid,Some(&valid));
    assert_eq!(transient.revalidate(&mut ready),[false; 3]);
    assert!(ready.skin.as_ref().is_some());
    let now=Instant::now();
    let flag=Arc::new(AtomicBool::new(false));
    let request = Job{identity:id.clone(), generation:1, ticket:7, cancelled:flag.clone()};
    let mut record = Record {
        ready:Some(ready), pending:true, generation:1, ticket:7, last:now, seen:now,
        failure:None, uuid_retry_after:Duration::ZERO, task:Some(flag.clone()),
    };
    std::fs::remove_file(&descriptor).unwrap();
    let missing = registry(&config);
    assert_eq!(missing.state(&config.loadlist[0]),Some(DescriptorState::Missing));
    let revoked = Settings::with_registry(2,&config,&missing,Some(&transient));
    record.refresh_settings(&id,&revoked,now);
    assert!(flag.load(Ordering::Acquire));
    assert!(request.run(|| panic!("retired work must not start")).is_none());
    assert!(!record.accepts(&id,1,7,id.epoch));
    let ready=record.ready.as_ref().unwrap();
    assert!(ready.skin.as_ref().is_none());
    assert_eq!(ready.cape.as_ref().unwrap().rgba[0],66);
    let mut fresh=Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let LoadResult::Textures(offline) = load(&mut fresh,&config,&id) else { panic!("local sibling remains available") };
    assert!(offline.skin.as_ref().is_none());
    assert_eq!(offline.cape.as_ref().unwrap().rgba[0],66);
    for generation in [3,5] {
        std::fs::write(&descriptor,schema).unwrap();
        let restored=Settings::with_registry(generation,&config,&registry(&config),Some(&revoked));
        assert_eq!(restored.sources,valid.sources);
        std::fs::remove_file(&descriptor).unwrap();
        let missing=Settings::with_registry(generation+1,&config,&registry(&config),Some(&restored));
        assert_eq!(missing.sources,revoked.sources);
    }
}

#[test]
fn final_fixes_equivalent_wire_urls_match_a_later_policy_rejection() {
    use crate::test_suite::{http_fixture::{Server,request},trust_local};
    use std::io::Write;
    let denied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let denied_endpoint = denied.local_addr().unwrap();
    let (tx,rx)=mpsc::sync_channel(1);
    let (addr, fixture)=Server::start(4,move |i,stream| {
        let request=request(stream);
        match i {
            0 | 2 => {
                let addr=rx.recv().unwrap();
                assert!(request.starts_with("GET /profile/Alice "));
                let path=if i==0 {"/skin.png?q=1"} else {"/folder/../skin.png?q=1"};
                reply(stream,"200 OK",format!(r#"{{"SKIN":{{"url":"http://{addr}{path}"}}}}"#).as_bytes());
            }
            1 => {
                assert!(request.starts_with("GET /skin.png?q=1 "));
                reply(stream,"200 OK",&solid_png(47,64));
            }
            _ => {
                assert!(request.starts_with("GET /skin.png?q=1 "));
                write!(stream,"HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{denied_endpoint}/new.png\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            }
        }
    });
    tx.send(addr).unwrap();
    let root=crate::test_suite::tempfile::tempdir().unwrap();
    let mut cfg=Config::parse(&format!(r#"{{"forceDisableCache":true,"loadlist":[
        {{"name":"A","type":"ElyByAPI","root":"http://{addr}/profile/"}}
    ]}}"#)).unwrap();
    trust_local(&mut cfg,addr);
    let mut resolver=Resolver::new(root.path().into(),Arc::new(AtomicBool::new(false))).unwrap();
    let id=Identity::new(1,"Alice".into());
    let LoadResult::Textures(mut ready)=load(&mut resolver,&cfg,&id) else { panic!("initial trusted Skin") };
    tx.send(addr).unwrap();
    let LoadResult::Textures(update)=load(&mut resolver,&cfg,&id) else { panic!("expected scoped rejection") };
    ready.merge(update);
    assert!(ready.skin.as_ref().is_none());
    assert_eq!(fixture.join().unwrap().len(),4);
    denied.set_nonblocking(true).unwrap();
    assert_eq!(denied.accept().unwrap_err().kind(),std::io::ErrorKind::WouldBlock);
}

mod declared_profile_rejection {
    use super::{load, reply, solid_png, AtomicBool, Arc, Change, Config, Identity, LoadResult, Ready, Resolver};
    use crate::profile::{Rejection, extensions::Registry};
    use crate::test_suite::{http_fixture::{Server, request}, tempfile, trust_local};
    use serde_json::json;
    use std::{fs, net::TcpListener};

    const A: &[u8] = br#"{"schema":1,"name":"A","priority":0,"requestPath":"a/{USERNAME}.json","textures":{"skin":"/skin"}}"#;
    const B: &[u8] = br#"{"schema":1,"name":"B","priority":0,"requestPath":"b/{USERNAME}.json","textures":{"cape":"/cape"}}"#;

    #[derive(Clone, Copy)]
    enum Refresh {
        Reject,
        Outage,
    }

    struct Fixture {
        root: tempfile::TempDir,
        config: Config,
        identity: Identity,
        requests_a: Server<String>,
        requests_b: Option<Server<String>>,
        images: Server<String>,
        denied: TcpListener,
    }

    impl Fixture {
        fn new(disk: bool, cape: bool, refreshes: &'static [Refresh]) -> Self {
            let root = tempfile::tempdir().unwrap();
            let descriptors = root.path().join("ProviderPlugins");
            fs::create_dir(&descriptors).unwrap();
            fs::write(descriptors.join("a.json"), A).unwrap();
            fs::write(descriptors.join("b.json"), B).unwrap();
            let denied = TcpListener::bind("127.0.0.1:0").unwrap();
            let denied_url = format!("http://{}/denied", denied.local_addr().unwrap());
            let (image_host, images) = Server::start(1, |_, stream| {
                let raw = request(stream);
                assert!(raw.starts_with("GET /shared.png "));
                reply(stream, "200 OK\r\nCache-Control: max-age=600", &solid_png(41, 32));
                raw
            });
            let image = format!("http://{image_host}/shared.png");
            let a_body = json!({"skin": image}).to_string();
            let (a, requests_a) = Server::start(1 + refreshes.len(), move |index, stream| {
                let raw = request(stream);
                assert!(raw.starts_with("GET /a/Alice.json "));
                if index == 0 {
                    reply(stream, "200 OK\r\nCache-Control: no-store", a_body.as_bytes());
                } else {
                    match refreshes[index - 1] {
                        Refresh::Reject => reply(stream, &format!("307 Temporary Redirect\r\nLocation: {denied_url}"), &[]),
                        Refresh::Outage => reply(stream, "503 Service Unavailable", &[]),
                    }
                }
                raw
            });
            let mut sources = vec![json!({"name":"A","type":"provider:a","root":format!("http://{a}/")})];
            let mut endpoints = vec![a, image_host];
            let requests_b = cape.then(|| {
                let body = json!({"cape": image}).to_string();
                let (b, requests) = Server::start(1, move |_, stream| {
                    let raw = request(stream);
                    assert!(raw.starts_with("GET /b/Alice.json "));
                    reply(stream, "200 OK\r\nCache-Control: max-age=600", body.as_bytes());
                    raw
                });
                sources.push(json!({"name":"B","type":"provider:b","root":format!("http://{b}/")}));
                endpoints.push(b);
                requests
            });
            let mut config = Config::parse(&json!({
                "loadlist": sources, "cacheExpiry": 0, "enableLocalProfileCache": disk
            }).to_string()).unwrap();
            for endpoint in endpoints {
                trust_local(&mut config, endpoint);
            }
            Self { root, config, identity: Identity::new(17, "Alice".into()), requests_a, requests_b, images, denied }
        }

        fn resolve(&self) -> LoadResult<Ready> {
            let mut resolver = Resolver::new(self.root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
            load(&mut resolver, &self.config, &self.identity)
        }

        fn ready(&self) -> Ready {
            let LoadResult::Textures(ready) = self.resolve() else { panic!("expected Ready update") };
            ready
        }

        fn fingerprint(&self, provider: usize) -> [u8; 32] {
            Registry::load(self.root.path(), &self.config)
                .fingerprint(&self.config.loadlist[provider]).unwrap()
        }

        fn finish(self) {
            self.requests_a.join().unwrap();
            if let Some(requests_b) = self.requests_b {
                requests_b.join().unwrap();
            }
            self.images.join().unwrap();
            self.denied.set_nonblocking(true).unwrap();
            assert_eq!(self.denied.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
        }
    }

    fn assert_rejection(update: &Ready, expected: [u8; 32]) {
        let [Rejection::Profile(actual)] = &update.rejections[0][..] else {
            panic!("expected one explicit Profile rejection");
        };
        assert_eq!(*actual, expected, "accepted and denied Profile must use identical Registry provenance");
    }

    #[test]
    fn test_a_security_rejection_clears_previous_ready() {
        let fixture = Fixture::new(false, false, &[Refresh::Reject]);
        let mut ready = fixture.ready();
        let access = ready.access[0].as_ref().unwrap().clone();
        assert!(ready.skin.as_ref().is_some());
        let update = fixture.ready();
        ready.merge(update.clone());
        assert!(ready.skin.as_ref().is_none(), "explicit Profile rejection left old Ready visible");
        assert!(ready.access[0].is_none());
        assert_rejection(&update, fixture.fingerprint(0));
        assert!(access.rejected_by(&update.rejections[0][0]));
        fixture.finish();
    }

    #[test]
    fn test_b_security_rejection_blocks_verified_disk_fallback() {
        let fixture = Fixture::new(true, false, &[Refresh::Outage, Refresh::Outage, Refresh::Reject]);
        let initial = fixture.ready();
        let location = initial.skin.as_ref().unwrap().location.clone();
        let path = fs::read_dir(fixture.root.path().join("ProfileCache")).unwrap()
            .next().unwrap().unwrap().path();
        let bytes = fs::read(&path).unwrap();
        let disk: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(disk["origins"][0]["source"], json!(fixture.fingerprint(0)));
        assert_eq!(disk["origins"][0]["profile_proofs"][0]["Verified"]["version"], 1);
        drop(initial);
        // A fresh Resolver can really recover the disk slot during a 503.
        let cached = fixture.ready();
        assert_eq!(cached.skin.as_ref().unwrap().location, location);
        assert!(cached.rejections.iter().all(Vec::is_empty));
        drop(cached);
        let update = fixture.ready();
        assert!(update.skin.as_ref().is_none(), "explicit rejection allowed a verified disk slot back into Ready");
        assert!(update.access[0].is_none());
        assert_rejection(&update, serde_json::from_value(disk["origins"][0]["source"].clone()).unwrap());
        assert_eq!(fs::read(path).unwrap(), bytes);
        fixture.finish();
    }

    #[test]
    fn test_c_security_rejection_preserves_the_other_providers_cape() {
        let fixture = Fixture::new(false, true, &[Refresh::Reject]);
        let mut ready = fixture.ready();
        let cape = ready.cape.as_ref().unwrap().location.clone();
        assert!(ready.skin.as_ref().is_some());
        ready.merge(fixture.ready());
        assert!(ready.skin.as_ref().is_none(), "A Skin survived explicit rejection");
        assert_eq!(ready.cape.as_ref().unwrap().location, cape);
        assert!(ready.access[1].as_ref().is_some());
        fixture.finish();
    }

    #[test]
    fn test_d_503_is_a_network_failure_and_keeps_previous_ready() {
        let fixture = Fixture::new(false, false, &[Refresh::Outage, Refresh::Outage]);
        assert!(fixture.ready().skin.as_ref().is_some());
        let LoadResult::NetworkFailure(error) = fixture.resolve() else { panic!("503 must remain a network failure") };
        assert!(error.contains("503"));
        fixture.finish();

        let fixture = Fixture::new(false, true, &[Refresh::Outage, Refresh::Outage]);
        let mut ready = fixture.ready();
        let location = ready.skin.as_ref().unwrap().location.clone();
        let update = fixture.ready();
        assert!(matches!(update.skin, Change::Keep));
        assert!(update.rejections.iter().all(Vec::is_empty));
        ready.merge(update);
        assert_eq!(ready.skin.as_ref().unwrap().location, location);
        assert!(ready.cape.as_ref().is_some());
        fixture.finish();
    }

    #[test]
    fn test_e_shared_url_and_descriptor_changes_keep_distinct_provenance() {
        let fixture = Fixture::new(false, true, &[Refresh::Reject]);
        let mut ready = fixture.ready();
        let a = ready.access[0].as_ref().unwrap();
        let b = ready.access[1].as_ref().unwrap();
        assert_eq!(a.url, b.url);
        let update = fixture.ready();
        let old = fixture.fingerprint(0);
        assert_rejection(&update, old);
        assert!(a.rejected_by(&update.rejections[0][0]));
        assert!(!b.rejected_by(&update.rejections[1][0]));
        assert_ne!(old, fixture.fingerprint(1));
        ready.merge(update);
        assert!(ready.skin.as_ref().is_none() && ready.cape.as_ref().is_some());

        let mut different = fixture.config.clone();
        different.loadlist[0].name = "A changed configuration".into();
        let registry = Registry::load(fixture.root.path(), &fixture.config);
        assert_ne!(registry.fingerprint(&different.loadlist[0]).unwrap(), old);
        fs::write(fixture.root.path().join("ProviderPlugins/a.json"), [A, b"\n"].concat()).unwrap();
        assert_ne!(fixture.fingerprint(0), old, "a new valid descriptor must get a new identity");
        fixture.finish();
    }
}

#[test]
fn overflow_roster_serves_the_tail_and_preserves_first_player() {
    let now = Instant::now();
    let mut window = RosterWindow::default();
    let mut seen = HashSet::new();
    for round in 0..6 {
        let mut players: Vec<_> = (0..609).map(|uuid| Identity {
            player: true, ..Identity::new(uuid, "Alex".into())
        }).collect();
        window.select(&mut players, now + Duration::from_secs(round * 5));
        assert_eq!(players.len(), MAX_PLAYERS);
        assert_eq!(players[0].uuid, 0);
        seen.extend(players.into_iter().map(|id| id.uuid));
    }
    assert_eq!(seen.len(), 609);
}

#[test]
fn first_wait_preserves_host_but_new_property_or_revision_clears_old_aliases() {
    let mut id = Identity { player: true, ..Identity::new(3, "Alex".into()) };
    let waiting = initial_player(&id).unwrap();
    assert!(matches!(waiting.skin, Change::Keep));
    assert!(matches!(waiting.cape, Change::Keep));
    assert!(matches!(waiting.elytra, Change::Keep));
    id.texture_property = Some("pending".into());
    assert!(matches!(initial_player(&id).unwrap().skin, Change::Clear));
    id.texture_property = None;
    id.revision = 2;
    assert!(matches!(initial_player(&id).unwrap().skin, Change::Clear));
}

#[test]
fn same_root_recovers_after_failed_open_and_players_survive_full_head_cache() {
    let temp = crate::test_suite::tempfile::tempdir().unwrap();
    let root = temp.path().join("CustomSkinLoader");
    std::fs::write(&root, b"temporarily blocked").unwrap();
    stop();
    poll(root.clone(), vec![]);
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        if ACTIVE.get().unwrap().lock().unwrap().as_ref().unwrap().loader.is_finished() {
            break;
        }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    poll(root.clone(), vec![]);
    std::fs::remove_file(&root).unwrap();
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("CustomSkinLoader.json"), br#"{"loadlist":[{"name":"LocalSkin","type":"Legacy","skin":"LocalSkin/skins/{USERNAME}.png"}]}"#).unwrap();
    let until = Instant::now() + Duration::from_secs(8);
    loop {
        poll(root.clone(), vec![]);
        if ACTIVE.get().unwrap().lock().unwrap().as_ref().unwrap().settings.read().unwrap().is_some() {
            break;
        }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(30));
    }
    let heads = (1..=MAX_HEADS + 1).map(|i| Identity {
        head: true, ..Identity::new(i as u128, format!("Head{i}"))
    }).collect();
    poll(root.clone(), heads);
    let me = Identity { player: true, ..Identity::new(9999, "Me".into()) };
    let results = poll_players(root, vec![me]);
    assert_eq!(results[0].uuid, 9999);
    assert_eq!(ACTIVE.get().unwrap().lock().unwrap().as_ref().unwrap().records.len(), MAX_HEADS + 1);
    stop();
}
