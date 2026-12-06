import json
import os
from pathlib import Path
import shutil
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from stage import CARGO_CONFIG_PATH, LEGACY_CARGO_CONFIG, LEGACY_HORIZON_LATE_DOCS, ROOT, config, inspect, json_bytes, sha, stage


class LauncherIsolation(unittest.TestCase):
    def test_versioned_workspace_names(self):
        from stage import workspace_name, workspace_version
        self.assertNotEqual(workspace_name("0.2.63"), workspace_name("0.2.6.3"))
        for pin, expected in [("0.2.5", "0.2.5"), ("0.2.6+compat.2", "0.2.6.2"),
                              ("0.2.6+compat.3", "0.2.6.3"),
                              ("0.2.7+compat.1", "0.2.7.1")]:
            self.assertEqual(workspace_version(pin), expected)
        for pin in ("0.2.6+custom.3", "../v025", "0.2.6+compat.03"):
            with self.assertRaises(ValueError):
                workspace_version(pin)

    def test_historical_change_is_reported_even_after_current_delivery(self):
        from audit_workspace import verify_history
        item = self.source / "outputs/old.hmod"
        item.parent.mkdir()
        item.write_bytes(b"old")
        before = {"outputs/old.hmod": sha(item)}
        new = self.source / "outputs/Horizon-CSL-0.2.6.3/current.hmod"
        new.parent.mkdir()
        new.write_bytes(b"new")
        self.assertEqual(verify_history(self.source, before, "0.2.6.3"), 1)
        item.write_bytes(b"different")
        with self.assertRaisesRegex(ValueError, "old.hmod .*changed"):
            verify_history(self.source, before, "0.2.6.3")

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        self.source = root / "source"
        self.workspace = root / "targets"
        self.source.mkdir()
        for folder in ("build-targets", "docs", "src"):
            shutil.copytree(ROOT / folder, self.source / folder, ignore=shutil.ignore_patterns("__pycache__"))
        for name in (".gitignore", "Cargo.toml", "Cargo.lock", "horizon-mod.toml", "LICENSE",
                     "NOTICE", "THIRD_PARTY_NOTICES.md", "README.md", "README_CN.md"):
            shutil.copyfile(ROOT / name, self.source / name)
        patcher = patch.dict(os.environ)
        patcher.start()
        self.addCleanup(patcher.stop)
        for name in ("CARGO_HOME", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_BUILD_BUILD_DIR",
                     "RUSTUP_HOME", "RUSTC", "CARGO_BUILD_RUSTC"):
            os.environ.pop(name, None)

    def stage(self, target, **kwargs):
        return stage(self.source, self.workspace, target, **kwargs)

    def check(self, target, **kwargs):
        return inspect(self.source, self.workspace, target, **kwargs)

    def manifest(self, target):
        return json.loads((target / "source-sha256.json").read_bytes())

    def horizon_sdk(self):
        sdk = self.workspace.parent / "official-sdk"
        api = sdk / "api/crates/horizon-mod-api"
        api.mkdir(parents=True)
        (api / "Cargo.toml").write_text("[package]\n", encoding="utf-8")
        (sdk / "api.lock").write_bytes(b"official lock fixture")
        (sdk / "sdk.json").write_bytes(json_bytes({
            "build": {"commit": "f1bb66f353cf67f2aa4665293fc75c8d91186fc7", "game": "26.3"},
            "package_format": 6, "content_api": "0.2", "toolchain": {"rust": "1.99.1"},
        }))
        return sdk

    def nclr_sdk(self, target="nclr-wasm"):
        settings = config(self.source / f"build-targets/{target}/target.toml")
        sdk = self.workspace / target / settings["sdk_path"]
        api = sdk / "sdk-tree/crates/horizon-mod-api"
        (api / "src").mkdir(parents=True)
        (api / "Cargo.toml").write_bytes(b"[package]\n")
        (api / "src/lib.rs").write_bytes(b"pub const MOD_ABI: u32 = 1;\n")
        (sdk / "toolchain.txt").write_bytes(
            f"{settings['rust_commit']}\nhost: {settings['rust_host']}\n".encode())
        tools = sdk / "tools"
        tools.mkdir()
        for name in ("check-sdk.ps1", "mod-build.ps1", "verify_mod.py"):
            (tools / name).touch()
        std = sdk / "std"
        std.mkdir()
        members = []
        for name in ("horizon-wasm-std-1.99.1.wasm", "horizon-wasm-std.wasm"):
            path = std / name
            path.write_bytes(b"fixture")
            members.append({"file": name, "bytes": 7, "sha256": sha(path)})
        (sdk / "sdk-lock.json").write_bytes(json_bytes({
            "mod_abi": 1, "client": {"mod_abi": 1, "source_commit": settings["launcher_commit"]},
            "sdk": {"upstream_commit": settings["upstream_commit"]}, "std_members": members,
            "toolchain": {"commit": settings["rust_commit"], "release": settings["rust"]},
            "build_policy": {"target": settings["wasm_target"]},
        }))
        return sdk

    def test_horizon_tracks_complete_authoritative_source(self):
        target = self.stage("horizon")
        manifest = self.manifest(target)
        self.assertEqual(manifest["scope"], "native-project")
        for name in ("Cargo.toml", "Cargo.lock", "horizon-mod.toml", "src/lib.rs"):
            self.assertEqual(manifest["files"][f"project/{name}"]["sha256"], sha(self.source / name))
        self.assertIn("build-inputs/stage.py", manifest["files"])
        self.assertEqual(self.check("horizon")["source_sync"], "match")

    def test_nclr_tracks_shared_core_only(self):
        native = self.stage("nclr-native")
        wasm = self.stage("nclr-wasm")
        staged = lambda root: {k: v for k, v in self.manifest(root)["files"].items()
                               if k.startswith("project/src/")}
        self.assertTrue(staged(wasm))
        self.assertEqual(staged(native), staged(wasm))
        for row in staged(wasm).values():
            self.assertEqual(row["sha256"], sha(self.source / row["source"]))
        self.assertFalse((wasm / "project/horizon-mod.toml").exists())
        self.assertFalse((native / "project/src/mixins").exists())
        self.assertEqual(self.check("nclr-wasm")["scope"], "shared-core-only")

    def test_horizon_sdk_and_artifacts_are_excluded_from_source_hashes(self):
        target = self.stage("horizon", sdk=self.horizon_sdk())
        (target / "artifacts/temp.hmod").touch()
        (target / "target/cache").touch()
        paths = self.manifest(target)["files"]
        self.assertFalse(any(".horizon/" in name or name.startswith(("artifacts/", "target/")) for name in paths))
        self.assertIsNotNone(self.check("horizon")["sdk"])

    def test_horizon_rejects_nclr_sdk(self):
        self.stage("nclr-wasm")
        sdk = self.nclr_sdk()
        with self.assertRaises(FileNotFoundError):
            self.stage("horizon", sdk=sdk)
        self.assertFalse((self.workspace / "horizon").exists())
        with self.assertRaisesRegex(ValueError, "only applies"):
            self.stage("nclr-native", nclr_sdk=sdk)

    def test_nclr_wasm_resolves_std_and_verifies_both_hashes(self):
        self.stage("nclr-wasm")
        sdk = self.nclr_sdk()
        self.stage("nclr-wasm", refresh=True, nclr_sdk=sdk)
        result = self.check("nclr-wasm")
        self.assertEqual(Path(result["paths"]["wasm_std_path"]), sdk / "std")
        self.assertEqual(result["sdk"]["mod_abi"], 1)
        self.assertEqual(len(result["sdk"]["std"]), 2)
        (sdk / "std/horizon-wasm-std.wasm").write_bytes(b"modified")
        with self.assertRaisesRegex(ValueError, "std hash"):
            self.check("nclr-wasm")

    def test_nclr_native_does_not_inherit_wasm_abi(self):
        self.stage("nclr-wasm")
        self.nclr_sdk()
        self.stage("nclr-native")
        self.assertIsNone(self.check("nclr-native")["sdk"])
        profile = self.source / "build-targets/nclr-native/target.toml"
        with profile.open("a", encoding="utf-8") as out:
            out.write("\nmod_abi = 1\n")
        with self.assertRaisesRegex(ValueError, "cannot inherit"):
            self.stage("nclr-native", refresh=True)

    def test_cargo_target_dirs_and_environment_stay_separate(self):
        dirs = [Path(self.check(t)["paths"]["target"]) for t in
                (self.stage(name).name for name in ("horizon", "nclr-native", "nclr-wasm"))]
        self.assertEqual(len(set(dirs)), 3)
        with patch.dict(os.environ, {"CARGO_TARGET_DIR": str(dirs[1])}):
            self.assertIn("CARGO_TARGET_DIR is set outside the selected target",
                          self.check("horizon", preflight=True)["build_blockers"])

    def test_artifacts_with_identical_names_remain_distinct(self):
        for name in ("horizon", "nclr-native", "nclr-wasm"):
            target = self.stage(name)
            (target / "artifacts/local.hmod").write_text(name, encoding="utf-8")
        for name in ("horizon", "nclr-native", "nclr-wasm"):
            path = Path(self.check(name)["paths"]["artifacts"]) / "local.hmod"
            self.assertEqual(path.read_text(encoding="utf-8"), name)

    def test_refresh_only_updates_selected_target(self):
        h = self.stage("horizon")
        other = self.stage("nclr-wasm")
        before = sha(other / "source-sha256.json")
        (self.source / "src/profile.rs").write_bytes(b"new authoritative shared source")
        self.stage("horizon", refresh=True)
        self.assertEqual((h / "project/src/profile.rs").read_bytes(), b"new authoritative shared source")
        self.assertEqual(before, sha(other / "source-sha256.json"))
        with self.assertRaisesRegex(ValueError, "authoritative source changed"):
            self.check("nclr-wasm")

    def test_failed_refresh_rolls_back_published_changes(self):
        target = self.stage("horizon")
        digest_before = sha(target / "source-sha256.json")
        inputs = ["README.md", "README_CN.md"]
        previous = [(target / "project" / name).read_bytes() for name in inputs]
        for name in inputs:
            (self.source / name).write_bytes(b"new")
        real_replace = os.replace

        def fail_second(src, dest):
            if "new" in src.parts and src.name == "README_CN.md":
                raise PermissionError("injected replace failure")
            real_replace(src, dest)

        with patch("stage.os.replace", side_effect=fail_second):
            with self.assertRaisesRegex(PermissionError, "injected"):
                self.stage("horizon", refresh=True)
        self.assertEqual([(target / "project" / n).read_bytes() for n in inputs], previous)
        self.assertEqual(sha(target / "source-sha256.json"), digest_before)

    def test_legacy_migration_fills_later_docs_but_detects_missing_original_doc(self):
        target = self.stage("horizon")
        manifest = self.manifest(target)
        legacy = self.workspace.parent / "release.zip"
        with zipfile.ZipFile(legacy, "w") as archive:
            for row in manifest["files"].values():
                if (name := row["source"]) is not None:
                    archive.write(self.source / name, f"Horizon-CSL-0.2.5/{name}")
        for path in (target / "build-inputs").iterdir():
            path.unlink()
        (target / "build-inputs").rmdir()
        (target / CARGO_CONFIG_PATH).unlink()
        (target / ".cargo").rmdir()
        (target / "project/.cargo").mkdir()
        (target / "project/.cargo/config.toml").write_bytes(LEGACY_CARGO_CONFIG)
        (target / "project/.gitignore").unlink()
        for name in LEGACY_HORIZON_LATE_DOCS:
            (target / name).unlink()
        old_manifest = {name.removeprefix("project/"): row["sha256"]
                        for name, row in manifest["files"].items()
                        if name.startswith("project/src/") and name.endswith(".rs")}
        (target / "source-sha256.json").write_bytes(json_bytes(old_manifest))
        original_doc = target / "project/docs/configuration.md"
        original_doc.unlink()
        with patch("stage.LEGACY_ZIP_SHA256", sha(legacy)):
            with self.assertRaisesRegex(ValueError, r"project/docs/configuration.md \(missing\)"):
                self.stage("horizon", refresh=True, legacy_baseline=legacy)
            shutil.copyfile(self.source / "docs/configuration.md", original_doc)
            self.stage("horizon", refresh=True, legacy_baseline=legacy)
        self.assertTrue(all((target / name).is_file() for name in LEGACY_HORIZON_LATE_DOCS))
        self.assertEqual(self.check("horizon")["source_sync"], "match")

    def test_refresh_preserves_sdk_toolchain_caches_and_results(self):
        target = self.stage("horizon", sdk=self.horizon_sdk())
        names = ("project/.horizon/sdk/api.lock", "toolchains/sentinel", "cargo-home/sentinel",
                 "target/sentinel", "artifacts/SHA256SUMS.txt")
        for name in names[1:]:
            (target / name).write_bytes(b"keep")
        before = {n: sha(target / n) for n in names}
        (self.source / "README.md").write_bytes(b"authoritative update")
        self.stage("horizon", refresh=True)
        self.assertEqual(before, {n: sha(target / n) for n in names})

    def test_reports_missing_and_untracked_files(self):
        target = self.stage("horizon")
        (target / "project/Cargo.lock").unlink()
        (target / "project/src/manual.rs").touch()
        with self.assertRaises(ValueError) as error:
            self.check("horizon")
        self.assertIn("project/Cargo.lock (missing)", str(error.exception))
        self.assertIn("project/src/manual.rs (unexpected)", str(error.exception))

    def test_manual_change_is_reported_and_preserved(self):
        target = self.stage("horizon")
        manual = target / "project/src/lib.rs"
        manual.write_bytes(b"manual edit")
        with self.assertRaisesRegex(ValueError, r"project/src/lib.rs \(changed\)"):
            self.stage("horizon", refresh=True)
        self.assertEqual(manual.read_bytes(), b"manual edit")
        with self.assertRaises(FileExistsError):
            self.stage("horizon")


if __name__ == "__main__":
    unittest.main()
