// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::test_suite::{
    http_fixture::{Server, request},
    tempfile, trust_local,
};
use std::{
    io::{Cursor, Write},
    sync::{Barrier, mpsc},
};

fn png(pigment: u8) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(64, 64, image::Rgba([pigment, 2, 3, 255]))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

fn respond(stream: &mut std::net::TcpStream, body: &[u8]) {
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
}

#[test]
fn stage1_minecraftcapes_and_wynntils_wire_contracts_use_the_resolved_uuid() {
    let asset = STANDARD.encode(png(81));
    let response = json!({"user":{"cosmetics":{
        "hasCape":false,"hasElytra":true,"texture":asset,
    }}})
    .to_string()
    .into_bytes();
    let (addr, fixture) = crate::test_suite::network_tests::responses(vec![
        (
            "200 OK",
            br#"[{"id":"0000000000000000000000000000002a","name":"Alice"}]"#.to_vec(),
        ),
        (
            "200 OK",
            br#"{"cape_url":"https://textures.minecraft.net/texture/fixture"}"#.to_vec(),
        ),
        ("200 OK", response),
    ]);
    let root = tempfile::tempdir().unwrap();
    let mut cfg = Config::parse(&json!({"loadlist":[
        {"name":"MinecraftCapes","type":"MinecraftCapesAPI","root":format!("http://{addr}/profile/")},
        {"name":"Wynntils fixture","type":"WynntilsAPI","root":format!("http://{addr}/wynntils")}
    ]}).to_string()).unwrap();
    trust_local(&mut cfg, addr);
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();

    // Obtain the synthetic player's UUID from the same HTTP parser on loopback.
    // Seed just the in-memory name lookup for the fixed Mojang service identifier.
    let (id, proof) = resolver
        .mojang_id(&format!("http://{addr}/"), "Alice", &cfg, None)
        .unwrap();
    assert_eq!(id, 42);
    let policy = Policy::for_config(&cfg);
    let key = serde_json::to_string(&(
        "https://api.mojang.com/profiles/minecraft",
        "alice",
        crate::network::user_agent(None),
        &policy.trusted_hosts,
        &policy.provider_hosts,
    ))
    .unwrap();
    resolver
        .names
        .lock()
        .unwrap()
        .insert(key, (Instant::now() + Duration::from_secs(60), id, proof));
    let profile = resolver
        .resolve(&cfg, "Alice", 999, &Profile::default())
        .unwrap();
    assert_eq!(
        profile.cape.as_deref(),
        Some("https://textures.minecraft.net/texture/fixture")
    );
    assert_eq!(
        profile.elytra,
        Some(format!("data:image/png;base64,{asset}"))
    );
    assert!(profile.skin.is_none());
    let wire = fixture.join().unwrap();
    assert!(wire[0].starts_with("POST /profiles/minecraft ") && wire[0].ends_with(r#"["Alice"]"#));
    assert!(wire[1].starts_with("GET /profile/0000000000000000000000000000002a "));
    assert!(
        wire[2].starts_with("POST /wynntils ")
            && wire[2].ends_with(r#"{"uuid":"00000000-0000-0000-0000-00000000002a"}"#)
    );
    println!("Mojang, MinecraftCapes and Wynntils wires: {wire:?}");
}

fn wait_for(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "workers did not register with the in-flight download"
        );
        std::thread::yield_now();
    }
}

fn skin(resolver: &mut Resolver, c: &Config, name: &str, id: u128) -> Arc<Vec<u8>> {
    let server = Profile::default();
    let LoadResult::Textures((_, result)) =
        resolver.resolve_for_render(c, name, id, Ok(&server), None, false)
    else {
        panic!("skin could not be loaded");
    };
    result.slots[0].as_ref().unwrap().0.0.rgba.clone()
}

#[test]
fn compat10_sixteen_forks_share_one_http_transfer_and_decoded_pixels() {
    let (arrived, receiving) = mpsc::sync_channel(1);
    let (release, blocked) = mpsc::sync_channel(1);
    let (addr, fixture) = Server::start(1, move |_, stream| {
        assert!(request(stream).starts_with("GET /shared.png "));
        arrived.send(()).unwrap();
        blocked.recv_timeout(Duration::from_secs(6)).unwrap();
        respond(stream, &png(78));
    });
    let d = tempfile::tempdir().unwrap();
    let mut c = Config::parse(&format!(
        r#"{{"loadlist":[{{"type":"Legacy","skin":"http://{addr}/shared.png"}}]}}"#
    ))
    .unwrap();
    trust_local(&mut c, addr);
    let c = Arc::new(c);
    let resolver = Resolver::new(d.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let gate = Arc::new(Barrier::new(17));
    let workers = (0..16)
        .map(|i| {
            let mut fork = resolver.fork();
            let (c, gate) = (c.clone(), gate.clone());
            std::thread::spawn(move || {
                gate.wait();
                skin(&mut fork, &c, &format!("Player{i}"), 1 + i)
            })
        })
        .collect::<Vec<_>>();
    gate.wait();
    receiving.recv_timeout(Duration::from_secs(6)).unwrap();
    wait_for(|| resolver.textures.participants() == 16);
    release.send(()).unwrap();
    let actual = workers
        .into_iter()
        .map(|w| w.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(fixture.join().unwrap().len(), 1);
    assert_eq!(actual[0][0], 78);
    assert!(actual.iter().all(|value| Arc::ptr_eq(value, &actual[0])));
    // 回环服务已关闭；另一 Worker 可从 HTTP 缓存取得并重用同一份解码像素。
    assert!(Arc::ptr_eq(
        &actual[0],
        &skin(&mut resolver.fork(), &c, "Later", 33)
    ));
}

#[test]
fn compat10_different_trust_scopes_and_user_agents_do_not_share_http_cache() {
    let (addr, fixture) = Server::start(3, |index, stream| {
        let req = request(stream);
        assert!(req.contains(if index == 2 { "agent-b" } else { "agent-a" }));
        respond(stream, &png(1 + index as u8));
    });
    let d = tempfile::tempdir().unwrap();
    let mut c = Config::parse(&format!(r#"{{"loadlist":[{{"type":"Legacy","skin":"http://{addr}/shared.png","userAgent":"agent-a"}}]}}"#)).unwrap();
    trust_local(&mut c, addr);
    let resolver = Resolver::new(d.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    assert_eq!(skin(&mut resolver.fork(), &c, "Alex", 1)[0], 1);
    // 额外 Provider 主机不适用于当前地址，但属于有效重定向信任范围。
    c.loadlist.push(
        Config::parse(r#"{"loadlist":[{"type":"CustomSkinAPI","root":"https://example.org/"}]}"#)
            .unwrap()
            .loadlist
            .remove(0),
    );
    c.force_load_all_textures = false;
    assert_eq!(skin(&mut resolver.fork(), &c, "Alex", 1)[0], 2);
    c.loadlist[0]
        .options
        .insert("userAgent".into(), json!("agent-b"));
    assert_eq!(skin(&mut resolver.fork(), &c, "Alex", 1)[0], 3);
    assert_eq!(fixture.join().unwrap().len(), 3);
}

#[test]
fn compat10_unrelated_urls_can_both_reach_their_servers_before_either_completes() {
    let (arrived, arrivals) = mpsc::sync_channel(2);
    let (release_left, left) = mpsc::sync_channel(1);
    let (release_right, right) = mpsc::sync_channel(1);
    let endpoint = |label, gate: mpsc::Receiver<()>| {
        let arrived = arrived.clone();
        Server::start(1, move |_, stream| {
            let input = request(stream);
            assert!(input.starts_with(&format!("GET /{label}.png ")));
            arrived.send(label).unwrap();
            gate.recv_timeout(Duration::from_secs(6)).unwrap();
            respond(stream, &png(label));
        })
    };
    let (left_addr, l) = endpoint(1, left);
    let (right_addr, r) = endpoint(2, right);
    let d = tempfile::tempdir().unwrap();
    let resolver = Resolver::new(d.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let worker = |addr, id| {
        let mut c = Config::parse(&format!(
            r#"{{"loadlist":[{{"type":"Legacy","skin":"http://{addr}/{id}.png"}}]}}"#
        ))
        .unwrap();
        trust_local(&mut c, addr);
        let mut fork = resolver.fork();
        std::thread::spawn(move || skin(&mut fork, &c, "Alex", id)[0])
    };
    let one = worker(left_addr, 1);
    let two = worker(right_addr, 2);
    let values = [
        arrivals.recv_timeout(Duration::from_secs(5)).unwrap(),
        arrivals.recv_timeout(Duration::from_secs(5)).unwrap(),
    ];
    assert_ne!(values[0], values[1]);
    release_left.send(()).unwrap();
    release_right.send(()).unwrap();
    assert_eq!((one.join().unwrap(), two.join().unwrap()), (1, 2));
    l.join().unwrap();
    r.join().unwrap();
}

#[test]
fn compat10_cancelled_waiter_and_unwound_leader_release_other_waiters_and_allow_retry() {
    use super::super::work::Flights;
    let jobs = Arc::new(Flights::<u8, u8>::default());
    let (started, receipt) = mpsc::sync_channel(1);
    let (release, blocked) = mpsc::sync_channel(1);
    let leader_jobs = jobs.clone();
    let leader = std::thread::spawn(move || {
        leader_jobs.run(1, &AtomicBool::new(false), || {
            started.send(()).unwrap();
            blocked.recv_timeout(Duration::from_secs(6)).unwrap();
            panic!("synthetic leader interruption");
        })
    });
    receipt.recv_timeout(Duration::from_secs(5)).unwrap();
    let waiter = |cancel: Arc<AtomicBool>| {
        let jobs = jobs.clone();
        std::thread::spawn(move || jobs.run(1, &cancel, || panic!("unexpected second leader")))
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let first = waiter(cancel.clone());
    let second = waiter(Arc::new(AtomicBool::new(false)));
    wait_for(|| jobs.participants() == 3);
    cancel.store(true, Ordering::Release);
    assert!(matches!(first.join().unwrap(), Err(Error::Cancelled)));
    release.send(()).unwrap();
    assert!(leader.join().is_err());
    assert!(matches!(second.join().unwrap(), Err(Error::Cancelled)));
    assert_eq!(jobs.run(1, &AtomicBool::new(false), || Ok(40)).unwrap(), 40);
}
