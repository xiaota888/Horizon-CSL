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
