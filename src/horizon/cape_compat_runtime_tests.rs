// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::test_suite::{
    http_fixture::{Server, request},
    tempfile, trust_local,
};
use image::{Rgba, RgbaImage};
use std::{io::Cursor, net::SocketAddr};

fn encode(image: &RgbaImage) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn stage3_cape_fixture(embedded: bool) -> RgbaImage {
    let mut image = RgbaImage::new(96, 48);
    image.put_pixel(5, 20, Rgba([17, 51, 85, 255]));
    image.put_pixel(32, 24, Rgba([192, 12, 29, 109]));
    if embedded {
        image.put_pixel(48, 8, Rgba([34, 68, 102, 255]));
    }
    image
}

fn stage3_cape_evidence(file: &str, bytes: &[u8]) {
    if let Some(path) = std::env::var_os("HORIZON_CSL_STAGE3_PIXELS") {
        let path = std::path::PathBuf::from(path);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join(file), bytes).unwrap();
    }
}

#[test]
fn stage3_cape_96x48_matches_java_sizes_pixels_and_pack_uv() {
    use crate::horizon::pack_wings;
    let mut wings = RgbaImage::new(64, 32);
    wings.put_pixel(30, 6, Rgba([18, 200, 158, 255]));
    stage3_cape_evidence("pack-wing.png", &encode(&wings));
    for (kind, original) in [
        ("plain", stage3_cape_fixture(false)),
        ("embedded", stage3_cape_fixture(true)),
    ] {
        let bytes = encode(&original);
        stage3_cape_evidence(&format!("{kind}-96x48.png"), &bytes);
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("cape.png"), &bytes).unwrap();
        let config =
            Config::parse(r#"{"loadlist":[{"type":"Legacy","cape":"cape.png"}]}"#).unwrap();
        let open = || Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let identity = Identity::new(1, "Alice".into());
        for sidecar in [None, Some(b"{broken".as_slice())] {
            if let Some(sidecar) = sidecar {
                std::fs::write(root.path().join("cape.png.mcmeta"), sidecar).unwrap();
                stage3_cape_evidence("invalid.mcmeta", sidecar);
            }
            let result = load(&mut open(), &config, &identity);
            let LoadResult::Textures(ready) = result else {
                println!(
                    "96×48 {kind}, metadata present={}: no drawable texture",
                    sidecar.is_some()
                );
                panic!("96×48 Cape must reach Ready");
            };
            let cape = ready.cape.as_ref().unwrap();
            let image = cape
                .hd
                .as_ref()
                .expect("96×48 Cape requires its original upload pixels");
            assert_eq!((image.width, image.height), (96, 48));
            assert_eq!(image.rgba.as_slice(), original.as_raw());
            assert!(cape.animation.is_none() && image.fractional_alpha);
            assert_eq!(cape.elytra_pixels, kind == "embedded");
            stage3_cape_evidence(&format!("{kind}-96x48-upload.rgba"), &image.rgba);

            if kind == "plain" {
                assert!(cape.location.starts_with(pack_wings::PLAIN_CAPE_PREFIX));
                let packed = pack_wings::compose_in_generation(
                    290_301,
                    &cape.location,
                    &image.rgba,
                    (96, 48),
                    || pack_wings::pack_wing_bytes(&wings),
                )
                .unwrap();
                assert_eq!((packed.width, packed.height), (96, 48));
                let pixel = |x: usize, y: usize| &packed.rgba[(y * 96 + x) * 4..][..4];
                assert_eq!(pixel(5, 20), &[17, 51, 85, 255]);
                assert_eq!(pixel(32, 24), &[192, 12, 29, 109]);
                assert_eq!(pixel(45, 9), &[18, 200, 158, 255]);
                assert_eq!(pixel(44, 9), &[0; 4]);
                stage3_cape_evidence("plain-96x48-pack-upload.rgba", &packed.rgba);
            } else {
                assert_eq!(
                    pack_wings::select(None, Some((&cape.location, cape.elytra_pixels)), |_| true),
                    Some(cape.location.as_str())
                );
            }
        }
        println!("{kind}: complete 96×48 RGBA with absent or invalid metadata");
    }
}

fn server_identity(address: SocketAddr) -> Identity {
    let mut identity = Identity::new(1, "Alice".into());
    identity.player = true;
    identity.texture_property = Some(
        STANDARD.encode(
            serde_json::json!({"profileId":format!("{:032x}",identity.uuid),
            "textures":{"CAPE":{"url":format!("http://{address}/cape.png")}}})
            .to_string(),
        ),
    );
    identity
}

fn ready(resolver: &mut Resolver, config: &Config, identity: &Identity) -> Ready {
    let LoadResult::Textures(ready) = load(resolver, config, identity) else {
        panic!("expected a rendered Cape");
    };
    ready
}

#[test]
fn stage3_cape_does_not_extend_skin_wing_or_other_nonstandard_dimensions() {
    let root = tempfile::tempdir().unwrap();
    let identity = Identity::new(1, "Alice".into());
    for (slot, size) in [
        ("cape", (96, 47)),
        ("cape", (97, 48)),
        ("cape", (96, 64)),
        ("elytra", (96, 48)),
        ("skin", (96, 48)),
    ] {
        let image = RgbaImage::from_pixel(size.0, size.1, Rgba([22, 24, 26, 255]));
        std::fs::write(root.path().join("input.png"), encode(&image)).unwrap();
        let config = Config::parse(&format!(
            r#"{{"loadlist":[{{"type":"Legacy","{slot}":"input.png"}}]}}"#
        ))
        .unwrap();
        let mut resolver =
            Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        if let LoadResult::Textures(ready) = load(&mut resolver, &config, &identity) {
            assert!(ready.skin.as_ref().is_none());
            assert!(ready.cape.as_ref().is_none());
            assert!(ready.elytra.as_ref().is_none());
        }
        println!("{slot} {size:?} yielded no drawable texture");
    }
}

#[test]
fn stage3_cape_96x48_server_wins_cache_restarts_and_revocation_keeps_the_local_cape() {
    let original = stage3_cape_fixture(true);
    let png = encode(&original);
    let (address, fixture) = Server::start(1, move |_, stream| {
        let request = request(stream);
        assert!(request.starts_with("GET /cape.png "));
        reply(stream, "200 OK\r\nCache-Control: max-age=600", &png);
        request
    });
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("local.png"), solid_png(72, 32)).unwrap();
    let mut config = Config::parse(r#"{"enableLocalProfileCache":true,"loadlist":[
        {"type":"GameProfile","name":"Server"},{"type":"Legacy","name":"Fallback","cape":"local.png"}
    ]}"#).unwrap();
    trust_local(&mut config, address);
    config.horizon_security.trusted_hosts[0].server_textures = true;
    let identity = server_identity(address);
    let open = || Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut current = ready(&mut open(), &config, &identity);
    let requests = fixture.join().unwrap();
    assert_eq!(requests.len(), 1);
    let restarted = ready(&mut open(), &config, &identity);
    for ready in [&current, &restarted] {
        let cape = ready.cape.as_ref().unwrap();
        let image = cape.hd.as_ref().unwrap();
        assert_eq!((image.width, image.height), (96, 48));
        assert_eq!(image.rgba.as_slice(), original.as_raw());
        assert!(cape.animation.is_none() && cape.elytra_pixels);
    }
    config.horizon_security.trusted_hosts[0].server_textures = false;
    assert_eq!(
        Settings::new(1, &config).revalidate(&mut current),
        [false, true, false]
    );
    assert!(current.cape.as_ref().is_none());
    current.merge(ready(&mut open(), &config, &identity));
    let fallback = current.cape.as_ref().unwrap();
    assert_eq!(fallback.rgba[0], 72);
    assert!(fallback.hd.is_none() && fallback.animation.is_none());
    println!("96×48 from server and cache, 64×32 local after policy revision: {requests:?}");
}

#[test]
fn stage3_cape_96x48_response_from_a_retired_generation_is_discarded() {
    let (started, received) = mpsc::sync_channel(0);
    let (release, proceed) = mpsc::sync_channel(0);
    let png = encode(&stage3_cape_fixture(true));
    let (address, fixture) = Server::start(1, move |_, stream| {
        let wire = request(stream);
        assert!(wire.starts_with("GET /cape.png "));
        started.send(()).unwrap();
        proceed.recv_timeout(Duration::from_secs(10)).unwrap();
        reply(stream, "200 OK", &png);
        wire
    });
    let identity = server_identity(address);
    let mut config = Config::parse(
        r#"{"forceDisableCache":true,"loadlist":[
        {"type":"GameProfile"},{"type":"Legacy","cape":"fallback.png"}
    ]}"#,
    )
    .unwrap();
    trust_local(&mut config, address);
    config.horizon_security.trusted_hosts[0].server_textures = true;
    let mut revoked = config.clone();
    revoked.horizon_security.trusted_hosts[0].server_textures = false;
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("fallback.png"), solid_png(77, 32)).unwrap();
    let open = || Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let cancelled = Arc::new(AtomicBool::new(false));
    let job = Job {
        identity: identity.clone(),
        generation: 7,
        ticket: 1,
        cancelled: cancelled.clone(),
    };
    let now = Instant::now();
    let mut record = Record {
        ready: None,
        pending: true,
        generation: 7,
        ticket: 1,
        failure: None,
        last: now,
        seen: now,
        uuid_retry_after: Duration::ZERO,
        task: Some(cancelled),
    };
    std::thread::scope(|scope| {
        let mut resolver = open();
        let worker = scope.spawn(move || job.run(|| load(&mut resolver, &config, &job.identity)));
        received.recv_timeout(Duration::from_secs(10)).unwrap();
        record.refresh_settings(&identity, &Settings::new(8, &revoked), Instant::now());
        record.ready = Some(ready(&mut open(), &revoked, &identity));
        release.send(()).unwrap();
        assert!(worker.join().unwrap().is_none());
    });
    assert!(!record.accepts(&identity, 7, 1, identity.epoch));
    let cape = record.ready.as_ref().unwrap().cape.as_ref().unwrap();
    assert_eq!(cape.rgba[0], 77);
    assert!(cape.hd.is_none());
    println!(
        "old 96×48 response released after revocation: {:?}",
        fixture.join().unwrap()
    );
}

#[test]
fn stage2_server_static_cape_beats_local_fallback_and_survives_cache_restart() {
    use crate::horizon::pack_wings;
    let (width, height) = (128, 128);
    let original = RgbaImage::from_fn(width, height, |x, y| {
        if x < 44 && y < 68 {
            Rgba([14, x as u8, y as u8, 255])
        } else {
            Rgba([0; 4])
        }
    });
    let bytes = encode(&original);
    let (address, fixture) = Server::start(3, move |step, stream| {
        let wire = request(stream);
        if step == 0 {
            assert!(wire.starts_with("GET /cape.png "));
            reply(stream, "200 OK\r\nCache-Control: max-age=600", &bytes);
        } else {
            assert!(wire.starts_with("GET /cape.png.mcmeta "));
            reply(stream, "404 Not Found", &[]);
        }
        wire
    });
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("local.png"), solid_png(71, 32)).unwrap();
    let mut config = Config::parse(r#"{"enableLocalProfileCache":true,"loadlist":[
        {"type":"GameProfile","name":"Server"},{"type":"Legacy","name":"Fallback","cape":"local.png"}
    ]}"#).unwrap();
    trust_local(&mut config, address);
    config.horizon_security.trusted_hosts[0].server_textures = true;
    let identity = server_identity(address);
    let open = || Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut current = ready(&mut open(), &config, &identity);
    let restored = ready(&mut open(), &config, &identity);
    let cape = restored.cape.as_ref().unwrap();
    assert!(cape.animation.is_none() && !cape.elytra_pixels);
    assert!(cape.location.starts_with(pack_wings::PLAIN_CAPE_PREFIX));
    assert_eq!(current.cape.as_ref().unwrap().location, cape.location);
    let upload = cape.hd.as_ref().unwrap();
    assert_eq!((upload.width, upload.height), (width, height));
    assert_eq!(upload.rgba.as_slice(), original.as_raw());

    // Use a fractional width so the host upload path needs to bake the active pack's wing UV.
    let mut wings = RgbaImage::new(192, 96);
    wings.put_pixel(75, 8, Rgba([28, 240, 91, 255]));
    let composite =
        pack_wings::compose_in_generation(1, &cape.location, &upload.rgba, (width, height), || {
            pack_wings::pack_wing_bytes(&wings)
        })
        .unwrap();
    assert_eq!((composite.width, composite.height), (192, 128));
    let pixel = |x: usize, y: usize| &composite.rgba[(y * 192 + x) * 4..][..4];
    assert_eq!(pixel(3, 66), &original.get_pixel(2, 66).0);
    assert_eq!(pixel(75, 10), &[28, 240, 91, 255]);
    assert_eq!(pixel(75, 9), &[0; 4]);
    assert!(
        pack_wings::compose_in_generation(
            2,
            &cape.location,
            &upload.rgba,
            (width, height),
            Vec::new
        )
        .is_none()
    );
    assert_eq!(
        pack_wings::select(
            Some("independent"),
            Some((&cape.location, cape.elytra_pixels)),
            |_| true
        ),
        Some("independent")
    );

    config.horizon_security.trusted_hosts[0].server_textures = false;
    assert_eq!(
        Settings::new(1, &config).revalidate(&mut current),
        [false, true, false]
    );
    current.merge(ready(&mut open(), &config, &identity));
    assert_eq!(current.cape.as_ref().unwrap().rgba[0], 71);
    println!(
        "server, cache restart, pack and local fallback: {:?}",
        fixture.join().unwrap()
    );
}

#[test]
fn stage2_denied_sidecar_only_crops_a_previously_proven_cape() {
    use std::io::ErrorKind;
    let original = RgbaImage::from_fn(128, 128, |x, y| Rgba([x as u8, y as u8, 111, 255]));
    let bytes = encode(&original);
    let never = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let denied = never.local_addr().unwrap();
    // Seed an authorized animation. The server then changes just the sidecar redirect.
    let (address, fixture) = Server::start(8, move |step, stream| {
        let wire = request(stream);
        match step {
            0 | 2 | 4 | 6 => {
                assert!(wire.starts_with("GET /cape.png "));
                reply(stream, "200 OK", &bytes);
            }
            _ => {
                assert!(wire.starts_with("GET /cape.png.mcmeta "));
                match step {
                    1 => reply(stream, "200 OK", br#"{"animation":{"frames":[1,0]}}"#),
                    3 | 5 => reply(
                        stream,
                        &format!("307 Temporary Redirect\r\nLocation: http://{denied}/denied"),
                        &[],
                    ),
                    _ => reply(stream, "404 Not Found", &[]),
                }
            }
        }
        wire
    });
    let root = tempfile::tempdir().unwrap();
    let mut config = Config::parse(
        r#"{"forceDisableCache":true,"loadlist":[{"type":"GameProfile","name":"Server"}]}"#,
    )
    .unwrap();
    trust_local(&mut config, address);
    config.horizon_security.trusted_hosts[0].server_textures = true;
    let identity = server_identity(address);
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut current = ready(&mut resolver, &config, &identity);
    assert!(current.cape.as_ref().unwrap().animation.is_some());
    let assert_static = |texture: &Texture, height| {
        assert!(texture.animation.is_none());
        let image = texture.hd.as_ref().unwrap();
        assert_eq!((image.width, image.height), (128, height));
        assert_eq!(
            image.rgba.as_slice(),
            &original.as_raw()[..(128 * height * 4) as usize]
        );
    };
    current.merge(ready(&mut resolver, &config, &identity));
    assert_static(current.cape.as_ref().unwrap(), 64);
    // A new identity has no evidence that its image was animated.
    let mut other = identity.clone();
    other.uuid = 2;
    other.texture_property = Some(
        STANDARD.encode(
            serde_json::json!({
                "profileId":format!("{:032x}",other.uuid),
                "textures":{"CAPE":{"url":format!("http://{address}/cape.png")}}
            })
            .to_string(),
        ),
    );
    assert_static(
        ready(&mut resolver, &config, &other).cape.as_ref().unwrap(),
        128,
    );
    current.merge(ready(&mut resolver, &config, &identity));
    assert_static(current.cape.as_ref().unwrap(), 64);
    never.set_nonblocking(true).unwrap();
    assert_eq!(never.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    println!(
        "authorized, denied, new identity, missing sidecar: {:?}",
        fixture.join().unwrap()
    );
}

#[test]
fn stage2_late_cape_metadata_cannot_reapply_after_reload() {
    let (started, received) = mpsc::sync_channel(0);
    let (release, proceed) = mpsc::sync_channel(0);
    let (address, fixture) = Server::start(2, move |index, stream| {
        let wire = request(stream);
        if index == 0 {
            assert!(wire.starts_with("GET /old.png "));
            reply(stream, "200 OK", &solid_png(210, 64));
        } else {
            assert!(wire.starts_with("GET /old.png.mcmeta "));
            started.send(()).unwrap();
            proceed.recv_timeout(Duration::from_secs(10)).unwrap();
            reply(stream, "200 OK", br#"{"animation":{"frames":[1,0]}}"#);
        }
        wire
    });
    let identity = Identity::new(1, "Alice".into());
    let mut old = Config::parse(&format!(
        r#"{{"forceDisableCache":true,"loadlist":[
        {{"type":"Legacy","name":"old","cape":"http://{address}/old.png"}}
    ]}}"#
    ))
    .unwrap();
    trust_local(&mut old, address);
    let new =
        Config::parse(r#"{"loadlist":[{"type":"Legacy","name":"new","cape":"new.png"}]}"#).unwrap();
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("new.png"), solid_png(47, 32)).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let job = Job {
        identity: identity.clone(),
        generation: 7,
        ticket: 1,
        cancelled: cancel.clone(),
    };
    let resolver = || Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let now = Instant::now();
    let mut record = Record {
        ready: None,
        pending: true,
        generation: 7,
        ticket: 1,
        failure: None,
        last: now,
        seen: now,
        uuid_retry_after: Duration::ZERO,
        task: Some(cancel),
    };
    std::thread::scope(|scope| {
        let mut worker_resolver = resolver();
        let worker =
            scope.spawn(move || job.run(|| load(&mut worker_resolver, &old, &job.identity)));
        received.recv_timeout(Duration::from_secs(10)).unwrap();
        record.refresh_settings(&identity, &Settings::new(8, &new), Instant::now());
        record.ready = Some(ready(&mut resolver(), &new, &identity));
        release.send(()).unwrap();
        assert!(worker.join().unwrap().is_none());
    });
    assert!(!record.accepts(&identity, 7, 1, identity.epoch));
    let cape = record.ready.as_ref().unwrap().cape.as_ref().unwrap();
    assert_eq!(cape.rgba[0], 47);
    assert!(cape.animation.is_none());
    println!(
        "old sidecar released after generation 8 applied: {:?}",
        fixture.join().unwrap()
    );
}

fn stage4_cape_fixture(embedded: bool) -> RgbaImage {
    let mut image = RgbaImage::new(160, 80);
    for y in 0..40 {
        for x in 0..53 {
            image.put_pixel(x, y, Rgba([(x * 3) as u8, (y * 5) as u8, 88, 255]));
        }
    }
    if embedded {
        image.put_pixel(70, 9, Rgba([34, 68, 102, 255]));
    }
    image
}

fn stage4_cape_evidence(file: &str, bytes: &[u8]) {
    if let Some(path) = std::env::var_os("HORIZON_CSL_STAGE4_PIXELS") {
        let path = std::path::PathBuf::from(path);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join(file), bytes).unwrap();
    }
}

#[test]
fn stage4_cape_160x80_preserves_full_pixels_and_pack_uv() {
    use crate::horizon::pack_wings;
    let mut wings = RgbaImage::new(64, 32);
    wings.put_pixel(30, 6, Rgba([18, 200, 158, 255]));
    stage4_cape_evidence("pack-wing.png", &encode(&wings));
    for (kind, original) in [("plain", stage4_cape_fixture(false)), ("embedded", stage4_cape_fixture(true))] {
        let bytes = encode(&original);
        stage4_cape_evidence(&format!("{kind}-160x80.png"), &bytes);
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("cape.png"), bytes).unwrap();
        let config = Config::parse(r#"{"loadlist":[{"type":"Legacy","cape":"cape.png"}]}"#).unwrap();
        let open = || Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
        let identity = Identity::new(1, "Alice".into());
        for metadata in [None, Some(b"{broken".as_slice())] {
            if let Some(sidecar) = metadata {
                std::fs::write(root.path().join("cape.png.mcmeta"), sidecar).unwrap();
            }
            let LoadResult::Textures(ready) = load(&mut open(), &config, &identity) else {
                panic!("160×80 {kind} Cape must reach Ready");
            };
            let cape = ready.cape.as_ref().unwrap();
            let image = cape.hd.as_ref().expect("160×80 requires native pixels");
            assert_eq!((image.width, image.height), (160, 80));
            assert_eq!(image.rgba.as_slice(), original.as_raw());
            assert!(cape.animation.is_none());
            assert_eq!(cape.elytra_pixels, kind == "embedded");
            stage4_cape_evidence(&format!("{kind}-160x80-upload.rgba"), &image.rgba);
            if kind == "plain" {
                let packed = pack_wings::compose_in_generation(
                    290_402, &cape.location, &image.rgba, (160, 80),
                    || pack_wings::pack_wing_bytes(&wings),
                ).unwrap();
                assert_eq!((packed.width, packed.height), (160, 80));
                let pixel = |x: usize, y: usize| &packed.rgba[(y * 160 + x) * 4..][..4];
                assert_eq!(pixel(5, 20), &[15, 100, 88, 255]);
                assert_eq!(pixel(75, 15), &[18, 200, 158, 255]);
                assert_eq!(pixel(74, 15), &[0; 4]);
                stage4_cape_evidence("plain-160x80-pack-upload.rgba", &packed.rgba);
            }
        }
    }
}

#[test]
fn stage4_cape_160x80_server_cache_and_revocation_preserve_slot_boundaries() {
    let original = stage4_cape_fixture(true);
    let png = encode(&original);
    let (address, fixture) = Server::start(1, move |_, stream| {
        let wire = request(stream);
        assert!(wire.starts_with("GET /cape.png "));
        reply(stream, "200 OK\r\nCache-Control: max-age=600", &png);
        wire
    });
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("local.png"), solid_png(72, 32)).unwrap();
    let mut config = Config::parse(r#"{"enableLocalProfileCache":true,"loadlist":[
        {"type":"GameProfile","name":"Server"},{"type":"Legacy","name":"Fallback","cape":"local.png"}
    ]}"#).unwrap();
    trust_local(&mut config, address);
    config.horizon_security.trusted_hosts[0].server_textures = true;
    let identity = server_identity(address);
    let open = || Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut current = ready(&mut open(), &config, &identity);
    let requests = fixture.join().unwrap();
    assert_eq!(requests.len(), 1);
    let restarted = ready(&mut open(), &config, &identity);
    for rendered in [&current, &restarted] {
        let cape = rendered.cape.as_ref().unwrap();
        let image = cape.hd.as_ref().unwrap();
        assert_eq!((image.width, image.height), (160, 80));
        assert_eq!(image.rgba.as_slice(), original.as_raw());
        assert!(cape.animation.is_none() && cape.elytra_pixels);
    }
    config.horizon_security.trusted_hosts[0].server_textures = false;
    assert_eq!(Settings::new(1, &config).revalidate(&mut current), [false, true, false]);
    assert!(current.cape.as_ref().is_none());
    current.merge(ready(&mut open(), &config, &identity));
    assert_eq!(current.cape.as_ref().unwrap().rgba[0], 72);

    for (slot, dimensions) in [
        ("skin", (160, 80)), ("elytra", (160, 80)),
        ("cape", (160, 79)), ("cape", (160, 81)), ("cape", (161, 80)), ("cape", (225, 112)), ("elytra", (224, 112)),
    ] {
        let bytes = encode(&RgbaImage::new(dimensions.0, dimensions.1));
        std::fs::write(root.path().join("candidate.png"), bytes).unwrap();
        let config = Config::parse(&format!(r#"{{"loadlist":[{{"type":"Legacy","{slot}":"candidate.png"}}]}}"#)).unwrap();
        if let LoadResult::Textures(found) = load(&mut open(), &config, &identity) {
            assert!(found.cape.as_ref().is_none() && found.skin.as_ref().is_none() && found.elytra.as_ref().is_none(),
                    "{slot} {dimensions:?} must not gain a drawable texture");
        }
    }
    // 224×112 was historically outside the whitelist. Its newly supported
    // cape-only path must preserve every pixel rather than merely pass decoding.
    let original = RgbaImage::from_fn(224, 112, |x, y| {
        Rgba([x as u8, y as u8, (x ^ y) as u8, 255])
    });
    std::fs::write(root.path().join("candidate.png"), encode(&original)).unwrap();
    let config = Config::parse(r#"{"loadlist":[{"type":"Legacy","cape":"candidate.png"}]}"#).unwrap();
    let found = ready(&mut open(), &config, &identity);
    let cape = found.cape.as_ref().unwrap();
    let hd = cape.hd.as_ref().unwrap();
    assert_eq!((hd.width, hd.height), (224, 112));
    assert_eq!(hd.rgba.as_slice(), original.as_raw());
    assert!(found.skin.as_ref().is_none() && found.elytra.as_ref().is_none());
    println!("160×80 server response and restart, followed by independent slot revocation and local Cape recovery: {requests:?}");
}
