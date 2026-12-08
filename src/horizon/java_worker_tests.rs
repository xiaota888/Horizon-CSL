// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::{
    profile::Profile,
    test_suite::{
        http_fixture::{Server, request},
        tempfile::{TempDir, tempdir},
        trust_local,
    },
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    thread,
};

pub(super) fn fixtures() -> PathBuf {
    std::env::var_os("HORIZON_CSL_JAVA_TEST_FIXTURES")
        .map(PathBuf::from)
        .expect("build the real Java fixtures with build_worker.py --fixtures")
}

pub(super) fn root() -> TempDir {
    let root = tempdir().unwrap();
    let fixtures = fixtures();
    for directory in ["JavaProviders", "JavaWorker"] {
        fs::create_dir(root.path().join(directory)).unwrap();
        for entry in fs::read_dir(fixtures.join(directory))
            .unwrap()
            .map(|entry| entry.unwrap())
        {
            fs::copy(
                entry.path(),
                root.path().join(directory).join(entry.file_name()),
            )
            .unwrap();
        }
    }
    root
}

pub(super) fn config(ids: &[&str]) -> Config {
    let sources: Vec<_> = ids
        .iter()
        .map(|id| json!({"name":id,"type":format!("java-provider:{id}")}))
        .collect();
    let mut config =
        Config::parse(&json!({"loadlist":sources, "forceDisableCache":true}).to_string()).unwrap();
    config
        .horizon_security
        .trusted_hosts
        .push(crate::security::HostTrust {
            host: "example.invalid".into(),
            ..Default::default()
        });
    config
}

pub(super) fn opener(root: &Path) -> Resolver {
    let mut resolver = release_opener(root);
    resolver.enable_java_migration_for_test();
    resolver
}

fn release_opener(root: &Path) -> Resolver {
    Resolver::new(root.into(), Arc::new(AtomicBool::new(false))).unwrap()
}

pub(super) fn lookup(resolver: &mut Resolver, config: &Config, name: &str) -> Result<Profile> {
    resolver.resolve(config, name, 42, &Profile::default())
}

pub(super) fn wait_for<T>(duration: Duration, mut test: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + duration;
    loop {
        if let Some(value) = test() {
            return value;
        }
        assert!(Instant::now() < deadline, "fixture deadline exceeded");
        thread::sleep(Duration::from_millis(10));
    }
}

pub(super) fn workers(root: &Path) -> Vec<PathBuf> {
    fs::read_dir(root.join("JavaWorker"))
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("java-worker-")
        })
        .map(|entry| entry.path())
        .collect()
}

fn assert_reaped(root: &Path) {
    wait_for(Duration::from_secs(5), || {
        workers(root).is_empty().then_some(())
    });
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn real_java_jar_zip_resources_callbacks_and_graceful_shutdown() {
    let instance = root();
    let mut resolver = opener(instance.path());
    for id in ["first", "second"] {
        let config = config(&[id]);
        let source = &config.loadlist[0];
        for name in ["Uuid", "Logged"] {
            let profile = lookup(&mut resolver, &config, name).unwrap();
            assert_eq!(
                profile.skin.as_deref(),
                Some(format!("https://example.invalid/{name}.png").as_str())
            );
            assert_eq!(profile.model, Model::Slim);
        }
        let scratch = workers(instance.path());
        assert_eq!(
            resolver
                .java_provider_resource(&config, source, "fixture/textures.txt")
                .unwrap(),
            b"https://example.invalid/"
        );
        if id == "second" {
            assert_eq!(
                resolver
                    .java_provider_resource(&config, source, "fixture/binary.bin")
                    .unwrap(),
                (0..=255).collect::<Vec<u8>>()
            );
        }
        assert!(matches!(
            resolver.java_provider_resource(&config, source, "fixture/missing"),
            Err(Error::NotFound)
        ));
        assert!(
            resolver
                .java_provider_resource(&config, source, "fixture/large.bin")
                .unwrap_err()
                .to_string()
                .contains("limit")
        );
        assert!(matches!(
            resolver.java_provider_resource(&config, source, "../worker.jar"),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            lookup(&mut resolver, &config, "Absent"),
            Err(Error::NotFound)
        ));
        assert!(
            lookup(&mut resolver, &config, "Failure")
                .unwrap_err()
                .to_string()
                .contains("callback")
        );
        assert!(lookup(&mut resolver, &config, "Alice").is_ok());
        assert_eq!(
            workers(instance.path()),
            scratch,
            "callback failure must preserve the live Worker"
        );
        let mut disabled = config.clone();
        disabled.loadlist.clear();
        assert!(lookup(&mut resolver, &disabled, "Alice").is_err());
        assert_reaped(instance.path());
    }
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn real_java_deadline_crash_restart_registration_and_archive_approval() {
    let instance = root();
    let mut resolver = opener(instance.path());
    let primary = config(&["first"]);
    let started = Instant::now();
    assert!(
        lookup(&mut resolver, &primary, "Slow")
            .unwrap_err()
            .to_string()
            .contains("deadline exceeded")
    );
    assert!(started.elapsed() < Duration::from_secs(15));
    assert_reaped(instance.path());
    assert!(
        lookup(&mut resolver, &primary, "Alice")
            .unwrap_err()
            .to_string()
            .contains("cooling down")
    );
    thread::sleep(Duration::from_millis(2100));
    assert!(lookup(&mut resolver, &primary, "Alice").is_ok());
    let before = workers(instance.path());
    assert_eq!(before.len(), 1);
    assert!(
        lookup(&mut resolver, &primary, "Crash")
            .unwrap_err()
            .to_string()
            .contains("stdout closed")
    );
    assert_reaped(instance.path());
    thread::sleep(Duration::from_millis(2100));
    assert!(lookup(&mut resolver, &primary, "Alice").is_ok());
    assert_ne!(workers(instance.path()), before);
    for (id, expected) in [
        ("init-failure", "initialization"),
        ("discovery-failure", "registration"),
        ("implicit-dependency", "registration"),
    ] {
        assert!(
            lookup(&mut resolver, &config(&[id]), "Alice")
                .unwrap_err()
                .to_string()
                .contains(expected)
        );
        assert_reaped(instance.path());
    }
    let directory = instance.path().join("JavaProviders");
    fs::write(directory.join("first.jar"), b"unapproved replacement").unwrap();
    assert!(
        lookup(&mut resolver, &primary, "Alice")
            .unwrap_err()
            .to_string()
            .contains("digest mismatch")
    );
    assert_reaped(instance.path());

    let bad = b"approved, but not a ZIP";
    fs::write(directory.join("first.jar"), bad).unwrap();
    fs::write(
        directory.join("first.json"),
        json!({"schema":1,"format":"jar","sha256": format!("{:x}", Sha256::digest(bad))})
            .to_string(),
    )
    .unwrap();
    assert!(
        lookup(&mut resolver, &primary, "Alice")
            .unwrap_err()
            .to_string()
            .contains("ZipException")
    );
    fs::remove_file(directory.join("first.jar")).unwrap();
    assert!(
        lookup(&mut resolver, &primary, "Alice")
            .unwrap_err()
            .to_string()
            .contains("unavailable")
    );
    assert_reaped(instance.path());
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn real_java_transport_faults_reject_bad_correlation_and_unbounded_input() {
    let instance = root();
    let kit = instance.path().join("JavaWorker");
    let fault = fs::read(fixtures().join("faulty-worker.jar")).unwrap();
    fs::write(kit.join("worker.jar"), &fault).unwrap();
    let approval = kit.join("approved.json");
    let mut kit: serde_json::Value = serde_json::from_slice(&fs::read(&approval).unwrap()).unwrap();
    kit["sha256"][0] = json!(format!("{:x}", Sha256::digest(&fault)));
    fs::write(approval, kit.to_string()).unwrap();
    let providers = instance.path().join("JavaProviders");
    let mut resolver = opener(instance.path());
    for (id, detail) in [
        ("version", "unsupported Java Worker IPC"),
        ("oversize", "oversized"),
        ("malformed", "response status"),
        ("unknown", "correlation"),
        ("duplicate", "correlation"),
    ] {
        for ext in ["jar", "json"] {
            fs::copy(
                providers.join(format!("first.{ext}")),
                providers.join(format!("{id}.{ext}")),
            )
            .unwrap();
        }
        let config = config(&[id]);
        if id == "duplicate" {
            assert!(matches!(
                lookup(&mut resolver, &config, "Alice"),
                Err(Error::NotFound)
            ));
        }
        let actual = lookup(&mut resolver, &config, "Bob")
            .unwrap_err()
            .to_string();
        assert!(
            actual.contains(detail),
            "{id} expected {detail}, got {actual}"
        );
        assert_reaped(instance.path());
    }
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn real_java_inflight_revocation_and_same_id_reactivation_keep_other_workers() {
    let instance = root();
    let path = instance.path();
    let both = config(&["first", "second"]);
    let old = Arc::new(java_worker::Registry::refresh(
        path,
        &both,
        &Default::default(),
    ));
    let old_source = old.fingerprint(&both.loadlist[0]).unwrap();
    let sibling = old.fingerprint(&both.loadlist[1]).unwrap();
    let mut resolver = opener(path);
    let stop = Arc::new(AtomicBool::new(false));
    resolver.use_java_registry(old.clone(), stop.clone());
    assert!(lookup(&mut resolver, &both, "Alice").is_ok());
    let mut sibling_resolver = opener(path);
    sibling_resolver.use_java_registry(old.clone(), stop.clone());
    assert!(
        sibling_resolver
            .java_provider_resource(&both, &both.loadlist[1], "fixture/binary.bin")
            .is_ok()
    );
    let mut registry = old.clone();
    for callback in ["Latch", "CrashLatch"] {
        let source_id = registry.fingerprint(&both.loadlist[0]).unwrap();
        registry = thread::scope(|scope| {
            let mut request = opener(path);
            request.use_java_registry(registry.clone(), stop.clone());
            let request_config = &both;
            let running = scope.spawn(move || lookup(&mut request, request_config, callback));
            let active = wait_for(Duration::from_secs(5), || {
                workers(path)
                    .into_iter()
                    .find(|p| p.join("callback-started").is_file())
            });
            // Other providers can complete a request while Java is blocked.
            assert_eq!(
                sibling_resolver
                    .java_provider_resource(&both, &both.loadlist[1], "fixture/textures.txt")
                    .unwrap(),
                b"https://example.invalid/"
            );
            let only_sibling = config(&["second"]);
            let removed = java_worker::Registry::refresh(path, &only_sibling, &registry);
            registry.retire_missing(&removed);
            registry.retire_missing(&removed);
            assert!(registry.fingerprint(&both.loadlist[0]).is_none());
            assert_eq!(removed.fingerprint(&both.loadlist[1]), Some(sibling));
            // Let the old callback return or crash as revocation reaches its pipe.
            let released = fs::write(active.join("release-callback"), b"go");
            assert!(
                released.is_ok() || !active.exists(),
                "old scratch should have been reaped"
            );
            let replacement = Arc::new(java_worker::Registry::refresh(path, &both, &removed));
            assert_ne!(replacement.fingerprint(&both.loadlist[0]), Some(source_id));
            assert_ne!(replacement.fingerprint(&both.loadlist[0]), Some(old_source));
            resolver.use_java_registry(replacement.clone(), stop.clone());
            assert!(lookup(&mut resolver, &both, "Logged").is_ok());
            assert!(matches!(running.join().unwrap(), Err(Error::Cancelled)));
            wait_for(Duration::from_secs(5), || (!active.exists()).then_some(()));
            replacement
        });
    }
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn real_java_runtime_revocation_cannot_publish_a_prepared_texture() {
    let instance = root();
    let root = instance.path();
    let (download, started) = mpsc::sync_channel(1);
    let (release, resume) = mpsc::sync_channel(1);
    let (address, http) = Server::start(2, move |index, stream| {
        assert!(request(stream).starts_with("GET /Paint.png "));
        if index == 0 {
            download.send(()).unwrap();
            resume.recv_timeout(Duration::from_secs(6)).unwrap();
        }
        let pixel = if index == 0 { 33 } else { 77 };
        let mut png = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(64, 64, image::Rgba([pixel, 0, 0, 255]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let bytes = png.into_inner();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        )
        .unwrap();
        stream.write_all(&bytes).unwrap();
    });
    let mut settings = config(&["first"]);
    trust_local(&mut settings, address);
    fs::write(
        root.join("CustomSkinLoader.json"),
        serde_json::to_vec(&settings).unwrap(),
    )
    .unwrap();
    let run = || {
        let _frame = policy_frame();
        let player = Identity::new(u128::from(address.port()), "Paint".into());
        poll(root.into(), vec![player])
    };
    let publish = || {
        ACTIVE
            .get()
            .unwrap()
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .settings
            .read()
            .unwrap()
            .clone()
            .unwrap()
    };
    wait_for(Duration::from_secs(6), || {
        run();
        started.try_recv().ok()
    });
    let old = publish();
    let approval = root.join("JavaProviders/first.json");
    let raw = fs::read(&approval).unwrap();
    fs::remove_file(&approval).unwrap();
    wait_for(Duration::from_secs(4), || {
        (publish().generation > old.generation).then_some(())
    });
    assert!(publish().java.fingerprint(&settings.loadlist[0]).is_none());
    fs::write(&approval, raw).unwrap();
    wait_for(Duration::from_secs(4), || {
        let current = publish();
        assert!(current.java.fingerprint(&settings.loadlist[0]).is_none());
        (current.java.diagnostics()[0]["restartRequired"] == true).then_some(())
    });
    release.send(()).unwrap();
    stop();
    let mut final_color = None;
    wait_for(Duration::from_secs(8), || {
        for update in run() {
            if let Some(skin) = update.skin.as_ref() {
                assert_ne!(skin.rgba[0], 33, "retired result reached Ready");
                final_color = Some(skin.rgba[0]);
            }
        }
        final_color
    });
    assert_eq!(final_color, Some(77));
    assert!(publish().java.fingerprint(&settings.loadlist[0]).is_some());
    assert_eq!(http.join().unwrap().len(), 2);
    *ACTIVE.get().unwrap().lock().unwrap() = None;
    assert_reaped(root);
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn real_java_missing_jdk_is_actionable() {
    let marker = "HORIZON_CSL_EXPECT_MISSING_JAVA";
    if std::env::var(marker).as_deref() != Ok("1") {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "horizon::runtime::java_worker_tests::real_java_missing_jdk_is_actionable",
            ])
            .env(marker, "1")
            .env("JAVA_HOME", fixtures().join("missing-jdk"))
            .output()
            .unwrap();
        let report = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && report.contains("1 passed"),
            "{report}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let instance = root();
    let mut resolver = opener(instance.path());
    assert!(
        lookup(&mut resolver, &config(&["first"]), "Alice")
            .unwrap_err()
            .to_string()
            .contains("Java 21 executable not found")
    );
    assert_reaped(instance.path());
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn approved_plugins_complete_existing_sites_in_place() {
    let instance = root();
    let path = instance.path();
    fs::create_dir(path.join("Plugins")).unwrap();
    let archive = fs::read(fixtures().join("JavaProviders/discovery.zip")).unwrap();
    install_discovery(path, "auto", "zip", &archive);
    let cfg = Config::parse(r#"{"loadlist":[
        {"name":"Before","type":"GameProfile"},
        {"name":"First","type":"Fixture","root":"Override"},
        {"name":"After","type":"GameProfile"},
        {"name":"Lower","type":"fixture","enabled":false},
        {"name":"Unrelated","type":"UnknownFixture"}
    ],"horizonSecurity":{"trustedHosts":[{"host":"example.invalid","ports":[443]}]}}"#).unwrap();
    let (mut release, registry) = java_worker::Release::start(path, &cfg);
    let effective = release.effective_config(&cfg, &registry);
    assert_eq!(effective.loadlist[0].name, "Before");
    assert_eq!(effective.loadlist[1].api, "java-provider:auto");
    assert_eq!(effective.loadlist[1].text("root"), Some("Override"));
    assert_eq!(effective.loadlist[2].name, "After");
    assert_eq!(cfg.loadlist[1].api, "Fixture");
    assert!(!effective.loadlist[3].enabled());
    assert_eq!(effective.loadlist[3].api, "fixture");
    assert!(release.recognizes_discovered_source(&cfg.loadlist[1]));
    assert!(release.recognizes_discovered_source(&cfg.loadlist[3]));
    assert!(!release.recognizes_discovered_source(&cfg.loadlist[4]));
    assert!(cfg.loadlist[4].validate().is_err());
    let reloaded = release.observe(path, &cfg, &registry);
    assert_eq!(registry.scope(), reloaded.scope());
    assert!(release.recognizes_discovered_source(&cfg.loadlist[1]));

    let mut edited = cfg.clone();
    edited.loadlist[1].options.insert("root".into(), "Edited".into());
    let retained = release.observe(path, &edited, &reloaded);
    let effective = release.effective_config(&edited, &retained);
    assert_eq!(effective.loadlist[1].api, "java-provider:auto");
    assert_eq!(effective.loadlist[1].text("root"), Some("Override"));
    assert_eq!(edited.loadlist[1].text("root"), Some("Edited"));
    assert_eq!(registry.scope(), retained.scope());
    assert_eq!(retained.diagnostics()[0]["restartRequired"], true);
    let (restarted, restarted_registry) = java_worker::Release::start(path, &edited);
    let effective = restarted.effective_config(&edited, &restarted_registry);
    assert_eq!(effective.loadlist[1].text("root"), Some("Edited"));

    edited.loadlist[1].options.insert("enabled".into(), false.into());
    let disabled = release.observe(path, &edited, &retained);
    retained.retire_missing(&disabled);
    assert_ne!(registry.scope(), disabled.scope());

    let mut resolver = release_opener(path);
    assert_eq!(lookup(&mut resolver, &cfg, "Alice").unwrap().skin.as_deref(),
        Some("https://example.invalid/Override-Alice.png"));
}

fn install_discovery(root: &Path, id: &str, format: &str, archive: &[u8]) {
    fs::write(root.join(format!("Plugins/{id}.{format}")), archive).unwrap();
    fs::write(
        root.join(format!("JavaProviders/{id}.json")),
        json!({"schema":1, "format":format, "sha256":format!("{:x}", Sha256::digest(archive)),
            "discover":true}).to_string(),
    ).unwrap();
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn approved_plugins_merge_all_new_defaults_and_isolate_bad_archives() {
    let instance = root();
    let path = instance.path();
    fs::create_dir(path.join("Plugins")).unwrap();
    let archive = fs::read(fixtures().join("JavaProviders/discovery.zip")).unwrap();
    install_discovery(path, "auto", "zip", &archive);
    install_discovery(path, "broken", "jar", b"invalid archive");
    let error = fs::read(fixtures().join("JavaProviders/discovery-failure.zip")).unwrap();
    install_discovery(path, "badspi", "zip", &error);
    install_discovery(path, "duplicate", "jar", &archive);
    fs::write(path.join("Plugins/duplicate.zip"), &archive).unwrap();
    fs::write(path.join("Plugins/unapproved.jar"), &archive).unwrap();
    install_discovery(path, "mismatch", "zip", &archive);
    fs::write(path.join("Plugins/mismatch.zip"), b"wrong digest").unwrap();
    install_discovery(path, "missing", "zip", &archive);
    fs::remove_file(path.join("Plugins/missing.zip")).unwrap();
    fs::create_dir(path.join("Plugins/nested")).unwrap();
    fs::write(path.join("Plugins/nested/unlisted.zip"), &archive).unwrap();

    let mut store = crate::config::ConfigStore::open(path).unwrap();
    assert!(store.generated());
    let mut cfg = store.current().clone();
    let stop = Arc::new(AtomicBool::new(false));
    let (mut release, active) = java_worker::Release::prepare(path, &mut cfg, true, &stop);
    let names: Vec<_> = cfg.loadlist.iter().map(|source| source.name.as_str()).collect();
    assert_eq!(names, ["GameProfile","Mojang","LittleSkin","BlessingSkin","First","ElyBy","TLauncher",
        "GlitchlessGames","Lower","LocalSkin","MinecraftCapes","OptiFine","CloakPlus"]);
    let found = release.effective_config(&cfg, &active);
    let providers: Vec<_> = found.loadlist.iter()
        .filter(|source| source.api.starts_with("java-provider:")).collect();
    assert_eq!(providers.len(), 2);
    assert!(providers.iter().all(|source| source.api == "java-provider:auto"));
    assert_eq!(workers(path).len(), 1);
    store.save_startup_defaults(cfg.loadlist.clone()).unwrap();
    let persisted = crate::config::ConfigStore::open(path).unwrap();
    assert!(!persisted.generated());
    assert_eq!(persisted.current().loadlist.len(), 13);

    let next = release.observe(path, &cfg, &active);
    assert_eq!(active.scope(), next.scope());
    assert_eq!(workers(path).len(), 1);

    // Disabling one site must not invalidate the other site or restart its Worker.
    let first = providers[0].clone();
    let lower = providers[1].clone();
    cfg.loadlist[4].options.insert("enabled".into(), json!(false));
    let disabled = release.observe(path, &cfg, &next);
    next.retire_missing(&disabled);
    assert!(disabled.fingerprint(&first).is_none());
    assert!(disabled.fingerprint(&lower).is_some());
    cfg.loadlist[4].options.remove("enabled");
    let restored = release.observe(path, &cfg, &disabled);
    assert!(restored.fingerprint(&first).is_none());

    fs::remove_file(path.join("JavaProviders/auto.json")).unwrap();
    let withdrawn = release.observe(path, &cfg, &restored);
    restored.retire_missing(&withdrawn);
    assert!(withdrawn.scope().is_empty());
    let effective = release.effective_config(&cfg, &withdrawn);
    assert!(effective.loadlist.iter().all(|source| source.api != "Fixture"));
    assert_eq!(cfg.loadlist.iter().filter(|source| source.api == "Fixture").count(), 2);
    assert_reaped(path);
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn approved_plugins_reject_duplicate_loaders_and_respect_disabled_manual_ids() {
    let instance = root();
    let path = instance.path();
    fs::create_dir(path.join("Plugins")).unwrap();
    let archive = fs::read(fixtures().join("JavaProviders/discovery.zip")).unwrap();
    for id in ["one","two"] {
        install_discovery(path, id, "zip", &archive);
    }
    let mut cfg = Config::parse(r#"{"loadlist":[
        {"name":"First","type":"Fixture"},
        {"name":"Builtin","type":"GameProfile"}
    ]}"#).unwrap();
    let (release, active) = java_worker::Release::start(path, &cfg);
    assert!(active.scope().is_empty());
    assert_eq!(release.effective_config(&cfg, &active).loadlist[0].api, "Fixture");
    assert_reaped(path);

    fs::remove_file(path.join("Plugins/two.zip")).unwrap();
    cfg.loadlist.push(Config::parse(r#"{"loadlist":[
        {"name":"Explicit","type":"java-provider:one","enabled":false}
    ]}"#).unwrap().loadlist.remove(0));
    let (_, active) = java_worker::Release::start(path, &cfg);
    assert!(active.scope().is_empty());
    assert!(workers(path).is_empty());
}
