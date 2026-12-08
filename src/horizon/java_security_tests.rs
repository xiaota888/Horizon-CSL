// SPDX-License-Identifier: GPL-3.0-only
use super::java_worker_tests::{config, fixtures, lookup, opener, root, wait_for, workers};
use crate::{error::Error, profile::Profile};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

fn install(
    root: &Path,
    id: &str,
    version: &str,
    archive: &Path,
    dependencies: &[(&str, &str, &str)],
) -> (PathBuf, Value) {
    let dir = root.join("JavaProviders").join(id).join(version);
    fs::create_dir_all(&dir).unwrap();
    let main = fs::read(archive).unwrap();
    fs::write(dir.join("provider.jar"), &main).unwrap();
    let mut locked = Vec::new();
    for (name, version, file) in dependencies {
        let bytes = fs::read(fixtures().join(file)).unwrap();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        fs::write(dir.join(format!("{hash}.jar")), bytes).unwrap();
        locked.push(json!({"id":name,"version":version,"sha256":hash}));
    }
    (
        dir,
        json!({"schema":2,"format":"jar","version":version,"sha256":format!("{:x}",Sha256::digest(main)),"dependencies":locked}),
    )
}

fn approve(root: &Path, id: &str, lock: &Value) {
    fs::write(
        root.join("JavaProviders").join(format!("{id}.json")),
        serde_json::to_vec(lock).unwrap(),
    )
    .unwrap();
}

const LIB: (&str, &str, &str) = ("helper", "1.2.0", "locked-dependency.jar");

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn release_policy_keeps_approved_workers_until_restart() {
    let instance = root();
    let path = instance.path();
    let cfg = config(&["first", "second"]);
    let v1 = install(path, "first", "one", &fixtures().join("locked.jar"), &[LIB]).1;
    approve(path, "first", &v1);
    let open = || crate::profile::resolver::Resolver::new(
        path.into(), std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))
    ).unwrap();
    let mut resolver = open();
    let (_, sibling) = cfg.loadlist.split_first().unwrap();
    let expected = Some("https://example.invalid/locked-Alice.png");
    assert_eq!(lookup(&mut resolver, &cfg, "Alice").unwrap().skin.as_deref(), expected);
    assert!(resolver.java_provider_resource(&cfg, &sibling[0], "fixture/binary.bin").is_ok());
    let first_worker = status(&resolver, "first", "workerId");
    let second_worker = status(&resolver, "second", "workerId");
    let old_generation = status(&resolver, "first", "generation");
    assert!(first_worker.is_string() && second_worker.is_string());
    assert_ne!(first_worker, second_worker);

    let v2 = install(path, "first", "two", &fixtures().join("locked.jar"),
        &[("helper", "2.0.0", "locked-dependency-v2.jar")]).1;
    approve(path, "first", &v2);
    let mut changed = cfg.clone();
    changed.loadlist[0].name = "renamed".into();
    assert_eq!(lookup(&mut resolver, &changed, "Alice").unwrap().skin.as_deref(), expected);
    assert!(resolver.java_provider_resource(&changed, &sibling[0], "fixture/binary.bin").is_ok());
    assert_eq!(status(&resolver, "first", "workerId"), first_worker);
    assert_eq!(status(&resolver, "second", "workerId"), second_worker);
    assert_eq!(status(&resolver, "first", "generation"), old_generation);
    assert_eq!(status(&resolver, "first", "restartRequired"), true);
    assert_eq!(workers(path).len(), 2);

    drop(resolver);
    wait_for(Duration::from_secs(8), || workers(path).is_empty().then_some(()));
    let mut restarted = open();
    assert_eq!(lookup(&mut restarted, &changed, "Alice").unwrap().skin.as_deref(),
        Some("https://example.invalid/locked-v2-Alice.png"));
    assert!(restarted.java_provider_resource(&changed, &sibling[0], "fixture/binary.bin").is_ok());
    assert_ne!(status(&restarted, "first", "generation"), old_generation);
    assert_eq!(status(&restarted, "first", "restartRequired"), false);
    drop(restarted);
    wait_for(Duration::from_secs(8), || workers(path).is_empty().then_some(()));
}

fn status(resolver: &crate::profile::resolver::Resolver, id: &str, field: &str) -> Value {
    resolver
        .java_provider_status()
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["providerId"] == id)
        .map(|row| row[field].clone())
        .unwrap_or(Value::Null)
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn locked_dependency_is_loaded_and_lock_violations_are_isolated() {
    let instance = root();
    let root = instance.path();
    let fixture = fixtures().join("locked.jar");
    let (directory, lock) = install(root, "first", "v2", &fixture, &[LIB]);
    let cfg = config(&["first"]);
    let open = || opener(root);
    approve(root, "first", &lock);
    let mut resolver = open();
    let profile = lookup(&mut resolver, &cfg, "Alice").unwrap();
    assert_eq!(
        profile.skin.as_deref(),
        Some("https://example.invalid/locked-Alice.png")
    );
    assert_eq!(status(&resolver, "first", "lockSchema"), 2);
    assert_eq!(status(&resolver, "first", "isolation"), "basic");
    assert_eq!(status(&resolver, "first", "workerState"), "running");
    assert!(status(&resolver, "first", "workerId").as_str().is_some());
    drop(resolver);

    for (change, expected) in [
        ("missing", "dependency_error"),
        ("duplicate", "dependency_error"),
        ("version_conflict", "dependency_error"),
        ("schema", "approval_invalid"),
        ("extra", "unexpected_installation_entries"),
        ("json", "invalid_json"),
    ] {
        let mut changed = lock.clone();
        let dependency = directory.join(format!(
            "{}.jar",
            lock["dependencies"][0]["sha256"].as_str().unwrap()
        ));
        let bytes = fs::read(&dependency).unwrap();
        match change {
            "missing" => fs::remove_file(&dependency).unwrap(),
            "duplicate" | "version_conflict" => {
                let mut duplicate = lock["dependencies"][0].clone();
                if change == "version_conflict" {
                    duplicate["version"] = json!("2.0");
                }
                changed["dependencies"]
                    .as_array_mut()
                    .unwrap()
                    .push(duplicate);
            }
            "schema" => changed["schema"] = json!(9),
            "extra" => fs::write(directory.join("unapproved.jar"), b"unexpected").unwrap(),
            _ => {}
        }
        approve(root, "first", &changed);
        if change == "json" {
            fs::write(root.join("JavaProviders/first.json"), b"{invalid").unwrap();
        }
        let mut resolver = open();
        assert!(lookup(&mut resolver, &cfg, "Alice").is_err(), "{change}");
        assert_eq!(
            status(&resolver, "first", "migration"),
            expected,
            "{change}"
        );
        assert!(
            lookup(&mut resolver, &config(&["second"]), "Alice").is_ok(),
            "{change}"
        );
        if change == "extra" {
            fs::remove_file(directory.join("unapproved.jar")).unwrap();
        }
        if change == "missing" {
            fs::write(&dependency, bytes).unwrap();
        }
    }

    approve(root, "first", &lock);
    let dependency = directory.join(format!(
        "{}.jar",
        lock["dependencies"][0]["sha256"].as_str().unwrap()
    ));
    fs::write(dependency, b"replacement").unwrap();
    assert!(
        lookup(&mut open(), &cfg, "Alice")
            .unwrap_err()
            .to_string()
            .contains("digest mismatch")
    );
    let (_, repaired) = install(root, "first", "v2", &fixture, &[LIB]);
    approve(root, "first", &repaired);
    fs::write(directory.join("provider.jar"), b"replacement").unwrap();
    assert!(
        lookup(&mut open(), &cfg, "Alice")
            .unwrap_err()
            .to_string()
            .contains("digest mismatch")
    );

    let (_, conflict) = install(
        root,
        "first",
        "conflict",
        &fixture,
        &[LIB, ("other", "1", "dependency-conflict.jar")],
    );
    for reverse in [false, true] {
        let mut conflict = conflict.clone();
        if reverse {
            conflict["dependencies"].as_array_mut().unwrap().reverse();
        }
        approve(root, "first", &conflict);
        assert!(
            lookup(&mut open(), &cfg, "Alice")
                .unwrap_err()
                .to_string()
                .contains("dependency_conflict")
        );
    }
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn hot_update_rolls_back_until_a_healthy_generation_is_committed() {
    let instance = root();
    let root = instance.path();
    let fixtures = fixtures();
    let version = |name, file: &Path, dependencies: &[(&str, &str, &str)]| {
        install(root, "first", name, file, dependencies).1
    };
    let legacy = root.join("JavaProviders/first.jar");
    approve(root, "first", &version("one", &legacy, &[]));
    let cfg = config(&["first", "second"]);
    let mut resolver = opener(root);
    let call = |resolver: &mut _, name| lookup(resolver, &cfg, name).unwrap().skin.unwrap();
    assert_eq!(
        call(&mut resolver, "Alice"),
        "https://example.invalid/Alice.png"
    );
    let sibling = resolver
        .java_provider_resource(&cfg, &cfg.loadlist[1], "fixture/textures.txt")
        .unwrap();
    let original = status(&resolver, "first", "generation");
    let sibling_id = status(&resolver, "second", "workerId");
    for (label, file, error) in [
        (
            "badinit",
            root.join("JavaProviders/init-failure.jar"),
            "initialization_failed",
        ),
        ("slowinit", fixtures.join("init-timeout.jar"), "timeout"),
        ("hash", fixtures.join("locked.jar"), "digest_mismatch"),
    ] {
        let mut candidate = version(label, &file, &[]);
        if label == "hash" {
            candidate["sha256"] = json!("0".repeat(64));
        }
        approve(root, "first", &candidate);
        wait_for(Duration::from_secs(10), || {
            assert_eq!(
                call(&mut resolver, "Alice"),
                "https://example.invalid/Alice.png"
            );
            (status(&resolver, "first", "migration") == error).then_some(())
        });
        assert_eq!(status(&resolver, "first", "generation"), original);
        assert_eq!(status(&resolver, "second", "workerId"), sibling_id);
    }
    for label in ["two", "three"] {
        let last = status(&resolver, "first", "generation");
        approve(
            root,
            "first",
            &version(label, &fixtures.join("locked.jar"), &[LIB]),
        );
        wait_for(Duration::from_secs(8), || {
            let _ = lookup(&mut resolver, &cfg, "Alice");
            (status(&resolver, "first", "version") == label).then_some(())
        });
        assert_eq!(
            call(&mut resolver, "Bob"),
            "https://example.invalid/locked-Bob.png"
        );
        assert_ne!(status(&resolver, "first", "generation"), last);
        assert_eq!(status(&resolver, "first", "migration"), "committed");
        assert_eq!(status(&resolver, "second", "workerId"), sibling_id);
    }
    fs::remove_file(root.join("JavaProviders/first.json")).unwrap();
    assert_eq!(
        call(&mut resolver, "Bob"),
        "https://example.invalid/Bob.png"
    );
    assert_eq!(status(&resolver, "first", "approval"), "unavailable");
    assert_eq!(
        resolver
            .java_provider_resource(&cfg, &cfg.loadlist[1], "fixture/textures.txt")
            .unwrap(),
        sibling
    );
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn migration_commits_once_and_cancels_the_old_inflight_callback() {
    let instance = root();
    let path = instance.path();
    let legacy = path.join("JavaProviders/first.jar");
    approve(
        path,
        "first",
        &install(path, "first", "one", &legacy, &[]).1,
    );
    let cfg = config(&["first"]);
    let mut registry = std::sync::Arc::new(crate::profile::java_worker::Registry::refresh(
        path,
        &cfg,
        &Default::default(),
    ));
    let previous = registry.fingerprint(&cfg.loadlist[0]).unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    thread::scope(|scope| {
        let mut old = opener(path);
        old.use_java_registry(registry.clone(), stop.clone());
        let config = &cfg;
        let task = scope.spawn(move || lookup(&mut old, config, "Latch"));
        let scratch = wait_for(Duration::from_secs(5), || {
            workers(path)
                .into_iter()
                .find(|dir| dir.join("callback-started").exists())
        });
        let candidate = install(path, "first", "two", &fixtures().join("locked.jar"), &[LIB]).1;
        approve(path, "first", &candidate);
        let next = wait_for(Duration::from_secs(3), || {
            let next = crate::profile::java_worker::Registry::refresh(path, &cfg, &registry);
            let effective = next.fingerprint(&cfg.loadlist[0])?;
            (effective != previous).then_some(next)
        });
        registry.retire_missing(&next);
        registry = std::sync::Arc::new(next);
        let _ = fs::write(scratch.join("release-callback"), b"go");
        let mut new = opener(path);
        new.use_java_registry(registry.clone(), stop.clone());
        assert_eq!(
            lookup(&mut new, &cfg, "Alice").unwrap().skin.as_deref(),
            Some("https://example.invalid/locked-Alice.png")
        );
        assert!(matches!(task.join().unwrap(), Err(Error::Cancelled)));
        wait_for(Duration::from_secs(5), || (!scratch.exists()).then_some(()));
    });
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn platform_boundary_probe_documents_file_network_and_limits() {
    let instance = root();
    let root = instance.path();
    let (_, lock) = install(
        root,
        "first",
        "probe",
        &root.join("JavaProviders/first.jar"),
        &[],
    );
    approve(root, "first", &lock);
    fs::write(root.join("JavaWorker/probe.txt"), b"synthetic probe").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = u128::from(listener.local_addr().unwrap().port());
    let mut resolver = opener(root);
    let profile = resolver
        .resolve(&config(&["first"]), "Probe", port, &Profile::default())
        .unwrap();
    if cfg!(target_os = "linux") {
        assert_eq!(
            profile.skin.as_deref(),
            Some("https://example.invalid/OutsidetrueNetfalseLimittrue")
        );
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    } else {
        assert_eq!(
            profile.skin.as_deref(),
            Some("https://example.invalid/OutsidetrueNettrueLimitfalse")
        );
        assert!(listener.accept().is_ok());
    }
    println!("actual fixture results: {:?}", profile.skin);
}

#[cfg(target_os = "linux")]
struct Identity(u32, String);
#[cfg(target_os = "linux")]
impl Identity {
    fn capture(pid: u32) -> Self {
        let birth = Self::status(pid).expect("child process started").1;
        Self(pid, birth)
    }
    fn status(pid: u32) -> Option<(String, String)> {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let data: Vec<_> = stat.rsplit_once(") ")?.1.split_whitespace().collect();
        Some((data.first()?.to_string(), data.get(19)?.to_string()))
    }
    fn stopped(&self) -> bool {
        Self::status(self.0).is_none_or(|(state, birth)| state == "Z" || birth != self.1)
    }
}

#[cfg(windows)]
struct Identity(std::os::windows::io::OwnedHandle);
#[cfg(windows)]
impl Identity {
    fn capture(pid: u32) -> Self {
        use std::os::windows::io::FromRawHandle;
        use windows_sys::Win32::System::Threading::OpenProcess;
        let handle = unsafe { OpenProcess(0x0010_0000, 0, pid) }; // SYNCHRONIZE
        assert!(!handle.is_null(), "test child process started");
        Self(unsafe { std::os::windows::io::OwnedHandle::from_raw_handle(handle) })
    }
    fn stopped(&self) -> bool {
        use std::os::windows::io::AsRawHandle;
        unsafe {
            windows_sys::Win32::System::Threading::WaitForSingleObject(self.0.as_raw_handle(), 0)
                == 0
        }
    }
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn native_process_tree_stops_on_revoke_timeout_and_crash_without_stopping_sibling() {
    for (index, name) in ["Tree", "TreeSlow", "TreeCrash"].into_iter().enumerate() {
        let instance = root();
        let path = instance.path();
        let (_, lock) = install(
            path,
            "first",
            "tree",
            &path.join("JavaProviders/first.jar"),
            &[],
        );
        approve(path, "first", &lock);
        let cfg = config(&["first", "second"]);
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let registry = std::sync::Arc::new(crate::profile::java_worker::Registry::refresh(
            path,
            &cfg,
            &Default::default(),
        ));
        let mut survivor = opener(path);
        survivor.use_java_registry(registry.clone(), stop.clone());
        let sibling = &cfg.loadlist[1];
        assert!(
            survivor
                .java_provider_resource(&cfg, sibling, "fixture/binary.bin")
                .is_ok()
        );
        let sibling_worker = status(&survivor, "second", "workerId");
        thread::scope(|scope| {
            let mut worker = opener(path);
            worker.use_java_registry(registry.clone(), stop.clone());
            let only_first = config(&["first"]);
            let task = scope.spawn(move || lookup(&mut worker, &only_first, name));
            let (parent, leaf) = wait_for(Duration::from_secs(5), || {
                workers(path).into_iter().find_map(|dir| {
                    let read = |f| fs::read_to_string(dir.join(f)).ok()?.parse::<u32>().ok();
                    let parent = read("parent.pid")?;
                    let leaf = read("leaf.pid")?;
                    Some((Identity::capture(parent), Identity::capture(leaf)))
                })
            });
            assert!(!parent.stopped() && !leaf.stopped());
            if index == 0 {
                let next = crate::profile::java_worker::Registry::refresh(
                    path,
                    &config(&["second"]),
                    &registry,
                );
                registry.retire_missing(&next);
                registry.retire_missing(&next);
            }
            let result = task.join().unwrap();
            match index {
                0 => assert!(result.is_ok() || matches!(result, Err(Error::Cancelled))),
                1 => assert!(
                    result
                        .unwrap_err()
                        .to_string()
                        .contains("deadline exceeded")
                ),
                _ => assert!(result.unwrap_err().to_string().contains("stdout closed")),
            }
            wait_for(Duration::from_secs(5), || {
                (parent.stopped() && leaf.stopped()).then_some(())
            });
            assert!(
                survivor
                    .java_provider_resource(&cfg, sibling, "fixture/binary.bin")
                    .is_ok()
            );
            assert_eq!(status(&survivor, "second", "workerId"), sibling_worker);
        });
    }
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn requested_restricted_mode_is_enforced_or_startup_fails_closed() {
    let instance = root();
    let path = instance.path();
    let (_, lock) = install(
        path,
        "first",
        "isolated",
        &fixtures().join("locked.jar"),
        &[LIB],
    );
    approve(path, "first", &lock);
    let mut cfg = config(&["first"]);
    cfg.loadlist[0]
        .options
        .insert("javaIsolation".into(), json!("restricted"));
    let mut resolver = opener(path);
    #[cfg(windows)]
    {
        let error = lookup(&mut resolver, &cfg, "Alice").unwrap_err();
        assert!(
            error
                .to_string()
                .contains("isolation/startup failed (Unsupported"),
            "{error}"
        );
        assert!(workers(path).is_empty());
        assert_eq!(
            status(&resolver, "first", "lastError"),
            "isolation_start_failed"
        );
    }
    #[cfg(target_os = "linux")]
    {
        let tree = path.join("JavaWorker");
        fs::write(tree.join("boundary-private.txt"), b"outside read").unwrap();
        fs::write(tree.join("boundary-config.json"), b"unchanged").unwrap();
        fs::create_dir(tree.join("sibling-private")).unwrap();
        fs::write(tree.join("sibling-private/data.txt"), b"sibling read").unwrap();
        assert!(lookup(&mut resolver, &cfg, "Alice").is_ok());
        let scratch = workers(path).pop().unwrap();
        std::os::unix::fs::symlink(
            tree.join("boundary-private.txt"),
            scratch.join("tmp/boundary-link"),
        )
        .unwrap();
        assert_eq!(
            lookup(&mut resolver, &cfg, "FileProbe")
                .unwrap()
                .skin
                .as_deref(),
            Some("https://example.invalid/files-restricted.png")
        );
        assert_eq!(status(&resolver, "first", "fileIsolation"), "landlock");
        assert_eq!(
            fs::read(tree.join("boundary-config.json")).unwrap(),
            b"unchanged"
        );
        assert_eq!(
            fs::read(scratch.join("tmp/sample.txt")).unwrap(),
            b"allowed"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn host_guardian_reclaims_two_real_worker_trees_after_exit_and_signals() {
    use std::{
        os::unix::process::ExitStatusExt,
        process::{Command, Stdio},
    };

    const MARKER: &str = "HORIZON_CSL_HARDENING_HOST_FIXTURE";
    if let Some(path) = std::env::var_os(MARKER) {
        let path = PathBuf::from(path);
        let mut active = Vec::new();
        for id in ["first", "second"] {
            // Both real archives include the process fixture. The second remains ZIP.
            let mut resolver = opener(&path);
            let config = config(&[id]);
            assert!(lookup(&mut resolver, &config, "Tree").is_ok());
            active.push(resolver);
        }
        fs::write(path.join("host-ready"), b"ready").unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(25);
        while !path.join("exit-host").exists() && std::time::Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        drop(active);
        return;
    }

    for signal in [
        None,
        Some(libc::SIGTERM),
        Some(libc::SIGKILL),
        Some(libc::SIGKILL),
    ] {
        let instance = root();
        let path = instance.path();
        let mut host = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored","--exact","horizon::runtime::java_security_tests::host_guardian_reclaims_two_real_worker_trees_after_exit_and_signals","--nocapture"])
            .env(MARKER, path)
            .stdin(Stdio::null())
            .spawn().unwrap();
        let processes = wait_for(Duration::from_secs(12), || {
            if !path.join("host-ready").exists() {
                return None;
            }
            let trees = workers(path);
            assert_eq!(trees.len(), 2);
            let mut all = Vec::new();
            for tree in trees {
                for f in ["worker.pid", "parent.pid", "leaf.pid"] {
                    let pid = fs::read_to_string(tree.join(f)).ok()?.parse().ok()?;
                    all.push(Identity::capture(pid));
                }
            }
            Some(all)
        });
        assert!(processes.iter().all(|process| !process.stopped()));
        if let Some(signal) = signal {
            assert_eq!(unsafe { libc::kill(host.id() as i32, signal) }, 0);
        } else {
            fs::write(path.join("exit-host"), b"exit").unwrap();
        }
        let exit = wait_for(Duration::from_secs(5), || host.try_wait().unwrap());
        assert_eq!(exit.signal(), signal);
        assert!(signal.is_some() || exit.success());
        wait_for(Duration::from_secs(6), || {
            processes.iter().all(Identity::stopped).then_some(())
        });
        let unowned = path.join("JavaWorker/java-worker-91689d6d41be4183ad5631aac04a1165");
        fs::create_dir(&unowned).unwrap();
        fs::write(unowned.join("owned-by-user"), b"fixture").unwrap();
        wait_for(Duration::from_secs(6), || {
            crate::profile::java_worker::recover_scratch(path);
            (workers(path) == [unowned.clone()]).then_some(())
        });
        crate::profile::java_worker::recover_scratch(path);
        assert_eq!(fs::read(unowned.join("owned-by-user")).unwrap(), b"fixture");
        let ownership_records = path.join("JavaWorker/.csl-scratch-ledger");
        assert_eq!(ownership_records.read_dir().unwrap().count(), 0);
        println!("host signal {signal:?}: both process trees stopped and owned scratch recovered");
    }
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn concurrent_migrations_commit_independently_across_crash_and_revocation() {
    let instance = root();
    let path = instance.path();
    let normal = path.join("JavaProviders/first.jar");
    let cfg = config(&["first", "second"]);
    for id in ["first", "second"] {
        approve(path, id, &install(path, id, "one", &normal, &[]).1);
    }

    let mut resolver = opener(path);
    assert!(lookup(&mut resolver, &cfg, "Alice").is_ok());
    let read = |resolver: &mut crate::profile::resolver::Resolver, id: &str| {
        let index = usize::from(id == "second");
        resolver.java_provider_resource(&cfg, &cfg.loadlist[index], "fixture/textures.txt")
    };
    assert!(read(&mut resolver, "second").is_ok());
    let old_a = status(&resolver, "first", "generation");
    let old_b = status(&resolver, "second", "generation");
    approve(
        path,
        "first",
        &install(
            path,
            "first",
            "crash",
            &fixtures().join("init-crash.jar"),
            &[],
        )
        .1,
    );
    approve(
        path,
        "second",
        &install(
            path,
            "second",
            "two",
            &fixtures().join("locked.jar"),
            &[LIB],
        )
        .1,
    );
    wait_for(Duration::from_secs(8), || {
        assert!(read(&mut resolver, "first").is_ok());
        let _ = read(&mut resolver, "second");
        (status(&resolver, "first", "migration") == "worker_exited"
            && status(&resolver, "second", "migration") == "committed")
            .then_some(())
    });
    assert_eq!(status(&resolver, "first", "generation"), old_a);
    assert_ne!(status(&resolver, "second", "generation"), old_b);
    assert_eq!(status(&resolver, "second", "version"), "two");

    approve(
        path,
        "first",
        &install(
            path,
            "first",
            "three",
            &fixtures().join("init-timeout.jar"),
            &[],
        )
        .1,
    );
    approve(
        path,
        "second",
        &install(path, "second", "three", &normal, &[]).1,
    );
    assert!(read(&mut resolver, "first").is_ok());
    assert_eq!(status(&resolver, "first", "migration"), "checking");
    fs::remove_file(path.join("JavaProviders/first.json")).unwrap();
    wait_for(Duration::from_secs(8), || {
        assert!(read(&mut resolver, "first").is_err());
        let _ = read(&mut resolver, "second");
        (status(&resolver, "second", "version") == "three").then_some(())
    });
    assert_eq!(status(&resolver, "first", "approval"), "unavailable");
    assert_eq!(status(&resolver, "second", "migration"), "committed");
    wait_for(Duration::from_secs(6), || {
        (workers(path).len() == 1).then_some(())
    });

    for id in ["first", "second"] {
        approve(path, id, &install(path, id, "four", &normal, &[]).1);
    }
    assert!(read(&mut resolver, "first").is_ok());
    for id in ["first", "second"] {
        approve(
            path,
            id,
            &install(path, id, "five", &fixtures().join("locked.jar"), &[LIB]).1,
        );
    }
    wait_for(Duration::from_secs(8), || {
        let _ = read(&mut resolver, "first");
        let _ = read(&mut resolver, "second");
        (status(&resolver, "first", "version") == "five"
            && status(&resolver, "second", "version") == "five")
            .then_some(())
    });
    assert_ne!(
        status(&resolver, "first", "generation"),
        status(&resolver, "second", "generation")
    );
    assert_eq!(status(&resolver, "first", "migration"), "committed");
    assert_eq!(status(&resolver, "second", "migration"), "committed");
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn candidate_exiting_after_health_does_not_replace_a_live_provider() {
    let instance = root();
    let path = instance.path();
    let id = "premature-exit";
    let worker = fs::read(fixtures().join("faulty-worker.jar")).unwrap();
    let kit = path.join("JavaWorker");
    let mut approved: Value =
        serde_json::from_slice(&fs::read(kit.join("approved.json")).unwrap()).unwrap();
    fs::write(kit.join("worker.jar"), &worker).unwrap();
    approved["sha256"][0] = json!(format!("{:x}", Sha256::digest(worker)));
    fs::write(
        kit.join("approved.json"),
        serde_json::to_vec(&approved).unwrap(),
    )
    .unwrap();

    let archive = path.join("JavaProviders/first.jar");
    fs::copy(
        &archive,
        path.join("JavaProviders").join(format!("{id}.jar")),
    )
    .unwrap();
    let hash = format!("{:x}", Sha256::digest(fs::read(&archive).unwrap()));
    approve(path, id, &json!({"schema":1,"format":"jar","sha256":hash}));
    let cfg = config(&[id]);
    let mut resolver = opener(path);
    let read = |resolver: &mut crate::profile::resolver::Resolver| {
        lookup(resolver, &cfg, "Alice").unwrap().skin.unwrap()
    };
    assert_eq!(read(&mut resolver), "https://example.invalid/old.png");
    let old = status(&resolver, id, "generation");
    approve(path, id, &install(path, id, "candidate", &archive, &[]).1);
    assert_eq!(read(&mut resolver), "https://example.invalid/old.png");
    let (scratch, process) = wait_for(Duration::from_secs(6), || {
        workers(path).into_iter().find_map(|dir| {
            let pid = fs::read_to_string(dir.join("health-ok.pid"))
                .ok()?
                .parse()
                .ok()?;
            Some((dir, Identity::capture(pid)))
        })
    });
    assert!(!process.stopped());
    fs::write(scratch.join("exit-candidate"), b"exit").unwrap();
    wait_for(Duration::from_secs(5), || process.stopped().then_some(()));

    wait_for(Duration::from_secs(6), || {
        assert_eq!(read(&mut resolver), "https://example.invalid/old.png");
        assert_eq!(status(&resolver, id, "generation"), old);
        let result = status(&resolver, id, "migration");
        (result == "unhealthy_candidate" || result == "worker_exited").then_some(())
    });
    wait_for(Duration::from_secs(5), || (!scratch.exists()).then_some(()));
}

#[path = "java_migration_race_tests.rs"]
mod migration_races;
