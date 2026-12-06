// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::test_suite::tempfile;

fn local_config(ttl: u64) -> Config {
    let mut c=Config::parse(r#"{"enableLocalProfileCache":true,"loadlist":[{"name":"Local","type":"CustomSkinAPI","root":"./"}]}"#).unwrap();
    c.cache_expiry = ttl;
    c
}
fn local(root: &Path) -> Resolver {
    Resolver::new(root.into(), Arc::new(AtomicBool::new(false))).unwrap()
}
fn save(root: &Path, skin: &str) {
    std::fs::write(root.join("Alice.json"), json!({"skin":skin}).to_string()).unwrap();
}
#[test]
fn monotonic_expiry_survives_forward_and_backward_wall_steps() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let mut r = local(root);
    let c = local_config(1);
    let t = Instant::now();
    let p = Profile::default();
    save(root, "a");
    let wall = &crate::network::TEST_WALL_SECONDS;
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            crate::network::TEST_WALL_SECONDS.set(None);
        }
    }
    let _reset = Reset;
    wall.set(Some(100000));
    let a = r
        .resolve_at(&c, "Alice", 1, Ok(&p), None, t)
        .unwrap()
        .profile;
    save(root, "b");
    for wall_time in [200000, 1] {
        wall.set(Some(wall_time));
        assert_eq!(crate::network::now(), wall_time);
        let hit = r
            .resolve_at(&c, "Alice", 1, Ok(&p), None, t + Duration::from_millis(999))
            .unwrap();
        assert_eq!(hit.profile, a);
    }
    let b = r
        .resolve_at(&c, "Alice", 1, Ok(&p), None, t + Duration::from_secs(1))
        .unwrap();
    assert_eq!(b.profile.skin.as_deref(), Some("./textures/b"));
}

#[test]
fn largest_supported_ttl_and_unrepresentable_deadline() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let mut r = local(root);
    let p = Profile::default();
    save(root, "long");
    assert!(Config::parse(r#"{"cacheExpiry":604801}"#).is_err());
    let start = Instant::now();
    let c = local_config(604800);
    let a = r
        .resolve_at(&c, "Alice", 1, Ok(&p), None, start)
        .unwrap()
        .profile;
    save(root, "next");
    assert_eq!(
        r.resolve_at(
            &c,
            "Alice",
            1,
            Ok(&p),
            None,
            start + Duration::from_secs(604799)
        )
        .unwrap()
        .profile,
        a
    );
    assert_ne!(
        r.resolve_at(
            &c,
            "Alice",
            1,
            Ok(&p),
            None,
            start + Duration::from_secs(604800)
        )
        .unwrap()
        .profile,
        a
    );
    // Rust callers may construct Config without going through the JSON validator.
    let mut overflow = local(root);
    overflow
        .resolve_at(&local_config(u64::MAX), "Alice", 1, Ok(&p), None, start)
        .unwrap();
    assert_eq!(
        overflow.profiles.len(),
        usize::from(start.checked_add(Duration::from_secs(u64::MAX)).is_some())
    );
}
#[test]
fn corrupt_disk_cannot_override_memory_or_turn_failure_into_empty_success() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let mut r = local(root);
    let c = local_config(2);
    save(root, "old");
    let p = Profile::default();
    let t = Instant::now();
    let a = r
        .resolve_at(&c, "Alice", 1, Ok(&p), None, t)
        .unwrap()
        .profile;
    let disk = std::fs::read_dir(root.join("ProfileCache"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    for bytes in [
        b"broken".as_slice(),
        serde_json::to_vec(&Profile::default()).unwrap().as_slice(),
    ] {
        std::fs::write(&disk, bytes).unwrap();
        std::fs::write(root.join("Alice.json"), b"bad").unwrap();
        assert_eq!(
            r.resolve_at(&c, "Alice", 1, Ok(&p), None, t)
                .unwrap()
                .profile,
            a
        );
        assert!(
            r.resolve_at(&c, "Alice", 1, Ok(&p), None, t + Duration::from_secs(2))
                .is_err()
        );
    }
    r.cancel.store(true, Ordering::Release);
    assert!(matches!(
        r.resolve_at(&c, "Alice", 1, Ok(&p), None, t),
        Err(Error::Cancelled)
    ));
    r.cancel.store(false, Ordering::Release);
    save(root, "recovered");
    assert_ne!(
        r.resolve_at(&c, "Alice", 1, Ok(&p), None, t + Duration::from_secs(3))
            .unwrap()
            .profile,
        a
    );
}
#[test]
fn concurrent_forks_publish_complete_disk_profiles_and_isolate_updates() {
    let d = tempfile::tempdir().unwrap();
    let mut r = local(d.path());
    let c = Config::parse(
        r#"{"enableLocalProfileCache":true,"loadlist":[{"type":"GameProfile","name":"Server"}]}"#,
    )
    .unwrap();
    let mut first = Profile::default();
    first.skin = Some("one".into());
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let mut fork = r.fork();
            let c = c.clone();
            let p = first.clone();
            std::thread::spawn(move || fork.resolve(&c, "Alice", 1, &p).unwrap())
        })
        .collect();
    for h in handles {
        assert_eq!(h.join().unwrap(), first);
    }
    let mut second = first.clone();
    second.skin = Some("two".into());
    r.resolve(&c, "Alice", 1, &second).unwrap();
    r.resolve(&c, "Alice", 2, &first).unwrap();
    let mut values: Vec<_> = std::fs::read_dir(d.path().join("ProfileCache"))
        .unwrap()
        .map(|f| {
            serde_json::from_slice::<Profile>(&std::fs::read(f.unwrap().path()).unwrap())
                .unwrap()
                .skin
                .unwrap()
        })
        .collect();
    values.sort();
    assert_eq!(values, ["one", "one", "two"]);
}

#[test]
fn conditional_profile_revalidation_fallback_and_recovery() {
    let d = tempfile::tempdir().unwrap();
    let mut r = local(d.path());
    let (addr, server) = crate::test_suite::network_tests::responses(vec![
        (
            "200 OK\r\nCache-Control: no-cache\r\nETag: \"1\"",
            br#"{"skin":"one"}"#.to_vec(),
        ),
        ("304 Not Modified\r\nCache-Control: no-cache", vec![]),
        ("503 Service Unavailable", vec![]),
        ("503 Service Unavailable", vec![]),
        (
            "200 OK\r\nCache-Control: no-store",
            br#"{"skin":"two"}"#.to_vec(),
        ),
    ]);
    let mut c=Config::parse(&json!({"cacheExpiry":0,"enableLocalProfileCache":true,"loadlist":[{"name":"Site","type":"CustomSkinAPI","root":format!("http://{addr}/")}]}).to_string()).unwrap();
    crate::test_suite::trust_local(&mut c, addr);
    let p = Profile::default();
    for (name, authoritative) in [("one", true), ("one", true), ("one", false), ("two", true)] {
        let x = r.resolve_detailed(&c, "Alice", 7, Ok(&p), None).unwrap();
        assert_eq!(x.authoritative, authoritative);
        assert!(x.profile.skin.unwrap().ends_with(name));
    }
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 5);
    assert!(
        requests[1]
            .to_ascii_lowercase()
            .contains("if-none-match: \"1\"")
    );
}

#[test]
fn final_fixes_migrate_only_independently_verified_local_slots() {
    let cfg = Config::parse(r#"{"loadlist":[
        {"name":"remote","type":"ElyByAPI","root":"https://example.org/"},
        {"name":"local","type":"Legacy","cape":"local/{USERNAME}.png"}
    ]}"#).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let registry = extensions::Registry::load(dir.path(), &cfg);
    let policy = Policy::for_config(&cfg);
    for legacy in [
        None,
        Some(vec![HttpProof::LegacyPolicy([0; 32])]),
        Some(vec![HttpProof::Route(Vec::new())]),
    ] {
        let mut old = DiskProfile {
            profile: Profile { skin: Some("https://example.org/old.png".into()),
                cape: Some("local/Alice.png".into()), ..Default::default() },
            checked_remote_urls: true,
            origins: Some([
                Origin { source: Some(cfg.loadlist[0].fingerprint()), profile_proofs: legacy,
                         remote: true, ..Default::default() }, Origin::default(), Origin::default(),
            ]),
        };
        let origins = old.revalidate_origins(&cfg, &policy, &registry, "Alice", 1);
        assert!(old.profile.skin.is_none());
        assert_eq!(old.profile.cape.as_deref(), Some("local/Alice.png"));
        assert_eq!(origins[1].source, Some(cfg.loadlist[1].fingerprint()));
        assert!(origins[1].profile_proofs.as_ref().unwrap().is_empty());
    }
}

#[test]
fn final_fixes_loads_an_old_local_slot_when_a_remote_provider_returns_503() {
    let dir = tempfile::tempdir().unwrap();
    let (endpoint, wire) = crate::test_suite::network_tests::responses(vec![
        ("503 Service Unavailable", vec![]),
        ("503 Service Unavailable", vec![]),
    ]);
    let mut config = Config::parse(&json!({
        "enableLocalProfileCache": true, "cacheExpiry": 0,
        "loadlist": [
            {"name":"Local", "type":"CustomSkinAPI", "root":"local/"},
            {"name":"Remote", "type":"ElyByAPI", "root":format!("http://{endpoint}/")}
        ]
    }).to_string()).unwrap();
    crate::test_suite::trust_local(&mut config, endpoint);
    let root = dir.path();
    std::fs::create_dir_all(root.join("ProfileCache")).unwrap();
    let hash = "0123456789abcdef0123456789abcdef01234567";
    let old = DiskProfile {
        profile: Profile {
            skin: Some(format!("http://{endpoint}/unverified.png")),
            cape: Some(format!("local/textures/{hash}")),
            ..Profile::default()
        },
        checked_remote_urls: false,
        origins: None,
    };
    let server = Profile::default();
    let exact_key = format!("{:x}", Sha256::digest(format!(
        "{:032x}:Alice:{}:{}:None", 1, serde_json::to_string(&config).unwrap(),
        serde_json::to_string(&server).unwrap(),
    )));
    std::fs::write(root.join("ProfileCache").join(format!("horizon-{exact_key}.json")),
        serde_json::to_vec(&old).unwrap()).unwrap();
    let restored = local(root).resolve(&config, "Alice", 1, &server).unwrap();
    assert_eq!(restored.cape, old.profile.cape);
    assert!(restored.skin.is_none());
    assert_eq!(wire.join().unwrap().len(), 2);
}
