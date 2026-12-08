// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::{
    config::Config,
    profile::{java_worker::Registry, resolver::Resolver},
};
use std::sync::{Arc, atomic::AtomicBool};

const STAGE_PROVIDER: &str = "stage-control";
const READY_TIMEOUT: Duration = Duration::from_secs(8);
const GATES: [&str; 10] = [
    "process-start",
    "before-hello",
    "after-hello",
    "register",
    "after-register",
    "init",
    "after-init",
    "before-health",
    "health",
    "after-health",
];

fn transport_fixture(root: &Path) -> Value {
    let worker = fs::read(fixtures().join("faulty-worker.jar")).unwrap();
    let kit = root.join("JavaWorker");
    let approval_path = kit.join("approved.json");
    let mut approval: Value = serde_json::from_slice(&fs::read(&approval_path).unwrap()).unwrap();
    approval["sha256"][0] = json!(format!("{:x}", Sha256::digest(&worker)));
    fs::write(kit.join("worker.jar"), &worker).unwrap();
    fs::write(approval_path, serde_json::to_vec(&approval).unwrap()).unwrap();
    let original = root.join("JavaProviders/first.jar");
    let legacy = root.join(format!("JavaProviders/{STAGE_PROVIDER}.jar"));
    fs::copy(original, &legacy).unwrap();
    json!({"schema":1, "format":"jar", "sha256":format!("{:x}",Sha256::digest(fs::read(legacy).unwrap()))})
}

fn read_skin(resolver: &mut Resolver, config: &Config) -> String {
    lookup(resolver, config, "Alice").unwrap().skin.unwrap()
}

fn launch_gated_candidate(root: &Path, stage: &str) {
    let fixture = fixtures().join(format!("migration-{stage}.jar"));
    let (_, lock) = install(root, STAGE_PROVIDER, stage, &fixture, &[]);
    approve(root, STAGE_PROVIDER, &lock);
}

fn wait_for_gate(root: &Path, stage: &str) -> (PathBuf, Identity) {
    let marker = format!("stage-{stage}.pid");
    wait_for(READY_TIMEOUT, || {
        workers(root).into_iter().find_map(|dir| {
            let pid = fs::read_to_string(dir.join(&marker)).ok()?.parse().ok()?;
            let identity = Identity::capture(pid);
            (!identity.stopped()).then_some((dir, identity))
        })
    })
}

fn wait_for_candidate(root: &Path, config: &Config, previous: &Registry) -> Registry {
    wait_for(READY_TIMEOUT, || {
        let candidate = Registry::refresh(root, config, previous);
        let source = &config.loadlist[0];
        (candidate.fingerprint(source) != previous.fingerprint(source)).then_some(candidate)
    })
}

fn load_one(resolver: &mut Resolver, registry: Arc<Registry>, id: &str) -> String {
    resolver.use_java_registry(registry, Arc::new(AtomicBool::new(false)));
    read_skin(resolver, &config(&[id]))
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn migration_matrix_recovers_from_fixture_crash_at_each_worker_stage() {
    let instance = root();
    let path = instance.path();
    let legacy = transport_fixture(path);
    approve(path, STAGE_PROVIDER, &legacy);
    let cfg = config(&[STAGE_PROVIDER]);
    let mut resolver = opener(path);
    assert_eq!(
        read_skin(&mut resolver, &cfg),
        "https://example.invalid/old.png"
    );
    let original = status(&resolver, STAGE_PROVIDER, "generation");

    for stage in GATES {
        launch_gated_candidate(path, stage);
        // A single observation starts the preflight. Leave the registry alone
        // until Java is stopped so the after-HEALTH response cannot publish.
        assert_eq!(
            read_skin(&mut resolver, &cfg),
            "https://example.invalid/old.png"
        );
        let (scratch, identity) = wait_for_gate(path, stage);
        fs::write(scratch.join("exit-candidate"), b"exit").unwrap();
        wait_for(READY_TIMEOUT, || identity.stopped().then_some(()));
        let outcome = wait_for(READY_TIMEOUT, || {
            assert_eq!(
                read_skin(&mut resolver, &cfg),
                "https://example.invalid/old.png"
            );
            assert_eq!(status(&resolver, STAGE_PROVIDER, "generation"), original);
            let outcome = status(&resolver, STAGE_PROVIDER, "migration");
            (outcome == "worker_exited" || outcome == "unhealthy_candidate").then_some(outcome)
        });
        wait_for(READY_TIMEOUT, || (!scratch.exists()).then_some(()));
        println!("migration crash gate {stage}: {outcome}, prior generation retained");
    }
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn migration_matrix_retires_all_workers_when_approval_is_withdrawn_at_each_stage() {
    let instance = root();
    let path = instance.path();
    let legacy = transport_fixture(path);
    let cfg = config(&[STAGE_PROVIDER]);
    let approval = path.join(format!("JavaProviders/{STAGE_PROVIDER}.json"));
    let mut resolver = opener(path);
    for stage in [
        "process-start",
        "before-hello",
        "register",
        "init",
        "health",
        "after-health",
    ] {
        approve(path, STAGE_PROVIDER, &legacy);
        assert_eq!(
            read_skin(&mut resolver, &cfg),
            "https://example.invalid/old.png"
        );
        launch_gated_candidate(path, stage);
        assert_eq!(
            read_skin(&mut resolver, &cfg),
            "https://example.invalid/old.png"
        );
        let (scratch, identity) = wait_for_gate(path, stage);
        fs::remove_file(&approval).unwrap();
        assert!(lookup(&mut resolver, &cfg, "Alice").is_err());
        assert_eq!(status(&resolver, STAGE_PROVIDER, "approval"), "unavailable");
        assert_eq!(status(&resolver, STAGE_PROVIDER, "migration"), "revoked");
        wait_for(READY_TIMEOUT, || {
            (identity.stopped() && !scratch.exists() && workers(path).is_empty()).then_some(())
        });
        println!("migration withdrawal gate {stage}: old and candidate workers stopped");
    }
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn migration_commit_rechecks_approval_and_worker_liveness() {
    let instance = root();
    let path = instance.path();
    let legacy = transport_fixture(path);
    let cfg = config(&[STAGE_PROVIDER]);
    let source = &cfg.loadlist[0];
    let mut resolver = opener(path);
    approve(path, STAGE_PROVIDER, &legacy);
    let initial = Arc::new(Registry::refresh(path, &cfg, &Registry::default()));
    assert_eq!(
        load_one(&mut resolver, initial.clone(), STAGE_PROVIDER),
        "https://example.invalid/old.png"
    );
    launch_gated_candidate(path, "after-health");
    let observed = Registry::refresh(path, &cfg, &initial);
    assert_eq!(observed.fingerprint(source), initial.fingerprint(source));
    let (scratch, identity) = wait_for_gate(path, "after-health");

    let mut selected = wait_for_candidate(path, &cfg, &initial);
    selected.confirm_candidate_approvals(&initial, &cfg);
    assert_ne!(selected.fingerprint(source), initial.fingerprint(source));
    fs::write(scratch.join("exit-candidate"), b"exit").unwrap();
    wait_for(READY_TIMEOUT, || identity.stopped().then_some(()));
    selected.confirm_candidate_liveness(&initial);
    assert_eq!(selected.fingerprint(source), initial.fingerprint(source));
    initial.retire_missing(&selected);
    assert_eq!(
        load_one(&mut resolver, Arc::new(selected), STAGE_PROVIDER),
        "https://example.invalid/old.png"
    );
    assert_eq!(
        status(&resolver, STAGE_PROVIDER, "migration"),
        "unhealthy_candidate"
    );
    wait_for(READY_TIMEOUT, || (!scratch.exists()).then_some(()));

    launch_gated_candidate(path, "first-profile");
    let mut selected = wait_for_candidate(path, &cfg, &initial);
    assert_ne!(selected.fingerprint(source), initial.fingerprint(source));
    fs::remove_file(path.join(format!("JavaProviders/{STAGE_PROVIDER}.json"))).unwrap();
    selected.confirm_candidate_approvals(&initial, &cfg);
    selected.confirm_candidate_liveness(&initial);
    initial.retire_missing(&selected);
    assert!(selected.fingerprint(source).is_none());
    assert!(initial.fingerprint(source).is_none());
    wait_for(READY_TIMEOUT, || workers(path).is_empty().then_some(()));
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn candidate_failure_after_commit_cannot_republish_the_revoked_generation() {
    let instance = root();
    let path = instance.path();
    let legacy = transport_fixture(path);
    let cfg = config(&[STAGE_PROVIDER]);
    let source = &cfg.loadlist[0];
    approve(path, STAGE_PROVIDER, &legacy);
    let initial = Arc::new(Registry::refresh(path, &cfg, &Registry::default()));
    let mut resolver = opener(path);
    assert_eq!(
        load_one(&mut resolver, initial.clone(), STAGE_PROVIDER),
        "https://example.invalid/old.png"
    );

    launch_gated_candidate(path, "first-profile");
    let mut candidate = wait_for_candidate(path, &cfg, &initial);
    candidate.confirm_candidate_approvals(&initial, &cfg);
    candidate.confirm_candidate_liveness(&initial);
    let new_fingerprint = candidate.fingerprint(source).unwrap();
    initial.retire_missing(&candidate);
    assert!(initial.fingerprint(source).is_none());
    let selected = Arc::new(candidate);
    resolver.use_java_registry(selected.clone(), Arc::new(AtomicBool::new(false)));
    thread::scope(|scope| {
        let cfg = &cfg;
        let resolver = &mut resolver;
        let call = scope.spawn(move || lookup(resolver, cfg, "Alice"));
        let (scratch, identity) = wait_for_gate(path, "first-profile");
        fs::write(scratch.join("exit-candidate"), b"exit").unwrap();
        let failure = call.join().unwrap().unwrap_err();
        assert!(failure.to_string().contains("stdout closed"), "{failure}");
        wait_for(READY_TIMEOUT, || {
            (identity.stopped() && !scratch.exists()).then_some(())
        });
    });
    assert_eq!(selected.fingerprint(source), Some(new_fingerprint));
    assert_eq!(status(&resolver, STAGE_PROVIDER, "migration"), "committed");

    fs::remove_file(path.join(format!("JavaProviders/{STAGE_PROVIDER}.json"))).unwrap();
    let withdrawn = Registry::refresh(path, &cfg, &selected);
    selected.retire_missing(&withdrawn);
    assert!(withdrawn.fingerprint(source).is_none());
    assert!(selected.fingerprint(source).is_none());
    assert!(initial.fingerprint(source).is_none());
}

#[test]
#[ignore = "requires Java 21 Worker fixtures"]
fn simultaneous_migrations_select_distinct_compiled_dependency_versions() {
    let instance = root();
    let path = instance.path();
    let legacy = path.join("JavaProviders/first.jar");
    let cfg = config(&["first", "second"]);
    for id in ["first", "second"] {
        approve(path, id, &install(path, id, "old", &legacy, &[]).1);
    }
    let initial = Arc::new(Registry::refresh(path, &cfg, &Registry::default()));
    let mut first = opener(path);
    let mut second = opener(path);
    assert_eq!(
        load_one(&mut first, initial.clone(), "first"),
        "https://example.invalid/Alice.png"
    );
    assert_eq!(
        load_one(&mut second, initial.clone(), "second"),
        "https://example.invalid/Alice.png"
    );

    let provider = fixtures().join("locked.jar");
    let v2 = ("helper", "2.0.0", "locked-dependency-v2.jar");
    let extra = ("metadata", "2.0.0", "dependency-metadata.jar");
    let a = install(path, "first", "with-v1", &provider, &[LIB]).1;
    let b = install(path, "second", "with-v2", &provider, &[v2, extra]).1;
    assert_ne!(
        a["dependencies"][0]["sha256"],
        b["dependencies"][0]["sha256"]
    );
    approve(path, "first", &a);
    approve(path, "second", &b);

    let mut registry = initial.clone();
    wait_for(READY_TIMEOUT, || {
        let mut next = Registry::refresh(path, &cfg, &registry);
        next.confirm_candidate_approvals(&registry, &cfg);
        next.confirm_candidate_liveness(&registry);
        registry.retire_missing(&next);
        registry = Arc::new(next);
        cfg.loadlist
            .iter()
            .all(|source| registry.fingerprint(source) != initial.fingerprint(source))
            .then_some(())
    });
    assert_eq!(
        load_one(&mut first, registry.clone(), "first"),
        "https://example.invalid/locked-Alice.png"
    );
    assert_eq!(
        load_one(&mut second, registry.clone(), "second"),
        "https://example.invalid/locked-v2-Alice.png"
    );
    let first_status = first.java_provider_status();
    let second_status = second.java_provider_status();
    assert_eq!(first_status[0]["dependencies"], a["dependencies"]);
    assert_eq!(second_status[1]["dependencies"], b["dependencies"]);
    assert_eq!(status(&first, "first", "migration"), "committed");
    assert_eq!(status(&second, "second", "migration"), "committed");

    for (failing, succeeding, failing_dep, succeeding_deps) in
        [(0, 1, v2, vec![v2, extra]), (1, 0, LIB, vec![LIB])]
    {
        let ids = ["first", "second"];
        let mut invalid = install(path, ids[failing], "bad-swap", &provider, &[failing_dep]).1;
        invalid["sha256"] = json!("0".repeat(64));
        let next = install(
            path,
            ids[succeeding],
            "upgrade",
            &provider,
            &succeeding_deps,
        )
        .1;
        let before = cfg
            .loadlist
            .iter()
            .map(|source| registry.fingerprint(source))
            .collect::<Vec<_>>();
        approve(path, ids[failing], &invalid);
        approve(path, ids[succeeding], &next);
        wait_for(READY_TIMEOUT, || {
            let mut next = Registry::refresh(path, &cfg, &registry);
            next.confirm_candidate_approvals(&registry, &cfg);
            next.confirm_candidate_liveness(&registry);
            registry.retire_missing(&next);
            registry = Arc::new(next);
            let status = registry.diagnostics();
            (status[failing]["migration"] == "digest_mismatch"
                && status[succeeding]["version"] == "upgrade")
                .then_some(())
        });
        assert_eq!(
            registry.fingerprint(&cfg.loadlist[failing]),
            before[failing]
        );
        assert_ne!(
            registry.fingerprint(&cfg.loadlist[succeeding]),
            before[succeeding]
        );
        assert_eq!(
            load_one(&mut first, registry.clone(), "first"),
            "https://example.invalid/locked-Alice.png"
        );
        assert_eq!(
            load_one(&mut second, registry.clone(), "second"),
            "https://example.invalid/locked-v2-Alice.png"
        );
        println!(
            "migration failure in {} retained its prior dependency while {} committed",
            ids[failing], ids[succeeding]
        );
    }

    for id in ["first", "second"] {
        fs::remove_file(path.join(format!("JavaProviders/{id}.json"))).unwrap();
    }
    let withdrawn = Registry::refresh(path, &cfg, &registry);
    registry.retire_missing(&withdrawn);
    assert!(
        cfg.loadlist
            .iter()
            .all(|source| withdrawn.fingerprint(source).is_none())
    );
    wait_for(READY_TIMEOUT, || workers(path).is_empty().then_some(()));
    println!(
        "simultaneous migration produced distinct v1/v2 results and independent approval records"
    );
}
