"""Stage and audit launcher workspaces. This script does not run a build."""
import argparse
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import stat
import subprocess
import tempfile
import tomllib
import zipfile


ROOT = Path(__file__).resolve().parents[1]
WINDOWS_SOURCE = Path(r"C:\Users\admin\Documents\Codex\2026-12-04\horizon-csl-rust-minecraft-horizon-mod")
WINDOWS_WORK_ROOT = Path(r"F:\Codex\Horizon-CSL\work")
TARGETS = ("horizon", "nclr-native", "nclr-wasm")
CORE_DIRS = ("config", "profile", "texture")
CORE_FILES = ("cache_file.rs", "error.rs", "network.rs", "profile.rs", "provider.rs", "security.rs")
PROJECT_FILES = (".gitignore", "Cargo.toml", "Cargo.lock", "horizon-mod.toml", "README.md",
                 "README_CN.md", "LICENSE", "NOTICE", "THIRD_PARTY_NOTICES.md")
BUILD_SCRIPTS = (
    "stage.py", "test_stage.py", "audit_workspace.py", "roster_probe.rs",
    "provider_probe.rs", "atlas_probe.rs", "session_evidence.py",
    "compare_pack_wings.py", "pack_wings_probe.rs",
    "compare_animated_wings.py", "animation_texture_probe.rs",
)
CARGO_CONFIG = b'[build]\ntarget-dir = "target"\n'
LEGACY_CARGO_CONFIG = b'[build]\ntarget-dir = "../target"\n'
CARGO_CONFIG_PATH = ".cargo/config.toml"
MANIFEST = "source-sha256.json"
LOCAL_PROJECT_DIRS = {".horizon", ".horizon-cache", "target"}
LEGACY_ZIP_SHA256 = "7fe2ea4be444ca9efd5e60dcf6e3237b482e99d5c60e431d5a923f62c2ce946d"
# These release notes were written after the 0.2.5 Horizon staging was created.
LEGACY_HORIZON_LATE_DOCS = {
    f"project/docs/{name}-0.2.5.md" for name in
    ("architecture", "launcher-compatibility", "security", "test-report", "texture-pipeline")
}


def sha(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def json_bytes(value):
    return (json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True) + "\n").encode()


def inside(root, relative):
    if not isinstance(relative, str) or "\\" in relative or ":" in relative:
        raise ValueError(f"expected a relative POSIX path: {relative!r}")
    path = PurePosixPath(relative)
    if path.is_absolute() or not path.parts or ".." in path.parts:
        raise ValueError(f"unsafe target path: {relative!r}")
    entry = root
    for part in path.parts:
        entry = entry / part
        try:
            linked = getattr(entry.lstat(), "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
        except FileNotFoundError:
            linked = False
        if entry.is_symlink() or linked:
            raise ValueError(f"linked path is not allowed: {entry}")
    if not entry.resolve().is_relative_to(root.resolve()):
        raise ValueError(f"path leaves its target: {entry}")
    return entry


def config(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def json_file(path):
    return json.loads(path.read_bytes())


def walk_files(folder, excluded=()):
    if not folder.exists():
        return
    for path in sorted(folder.iterdir()):
        if path.name in excluded:
            continue
        inside(folder, path.name)
        if path.is_dir():
            yield from walk_files(path)
        elif path.is_file():
            yield path
        else:
            raise ValueError(f"unsupported workspace entry: {path}")


def source_inputs(source, profile, target):
    """Return destination-relative paths mapped to authoritative source paths."""
    def tree(root):
        return (p.relative_to(source).as_posix() for p in walk_files(inside(source, root)))

    if target == "horizon":
        files = [*PROJECT_FILES]
        for root in ("src", "docs", "assets", "data"):
            files.extend(tree(root))
    else:
        files = ["LICENSE", *(f"src/{name}" for name in CORE_FILES)]
        for name in CORE_DIRS:
            files.extend(tree(f"src/{name}"))
    inputs = {f"project/{name}": name for name in files}
    inputs["target.toml"] = profile.relative_to(source).as_posix()
    for name in BUILD_SCRIPTS:
        inputs[f"build-inputs/{name}"] = f"build-targets/{name}"
    return inputs


def read_target(source, workspace, target):
    if target not in TARGETS:
        raise ValueError(f"unknown target: {target}")
    source, workspace = Path(source).resolve(strict=True), Path(workspace).resolve()
    if workspace.is_relative_to(source) or source.is_relative_to(workspace):
        raise ValueError("source and targets must be in separate directory trees")
    for name in ("Cargo.toml", "Cargo.lock", "horizon-mod.toml", "src/lib.rs"):
        if not inside(source, name).is_file():
            raise ValueError(f"authoritative source is missing {name}: {source}")
    if config(source / "horizon-mod.toml").get("id") != "horizon_csl":
        raise ValueError(f"unexpected authoritative project: {source}")
    profile = inside(source, f"build-targets/{target}/target.toml")
    settings = config(profile)
    if settings["id"] != target:
        raise ValueError(f"target id does not match directory: {profile}")
    if target == "horizon":
        binding = config(source / "horizon-mod.toml")["native"]
        if (binding["horizon"], binding["game"], binding["mixins"]) != (
                settings["sdk_commit"], settings["game"], settings["mixins_commit"]):
            raise ValueError("Horizon target pin differs from the authoritative mod manifest")
        sdk_dependency = config(source / "Cargo.toml")["dependencies"]["horizon-mod-api"]["path"]
        if PurePosixPath("project", sdk_dependency) != PurePosixPath(settings["sdk_path"], "api/crates/horizon-mod-api"):
            raise ValueError("Horizon Cargo SDK path differs from target configuration")
    dest = inside(workspace, target)
    return source, dest, settings, source_inputs(source, profile, target)


def validate_horizon_sdk(sdk, settings):
    meta = json_file(inside(sdk, "sdk.json"))
    if (meta.get("build", {}).get("commit") != settings["sdk_commit"]
            or meta["build"].get("game") != settings["game"]
            or meta.get("package_format") != settings["sdk_package_format"]
            or meta.get("content_api") != settings["content_api"]
            or meta.get("toolchain", {}).get("rust") != settings["rust"]):
        raise ValueError(f"Horizon SDK differs from this target's pin: {sdk}")
    for path in ("api.lock", "api/crates/horizon-mod-api/Cargo.toml"):
        if not inside(sdk, path).is_file():
            raise ValueError(f"Horizon SDK is missing {path}: {sdk}")
    return {"commit": meta["build"]["commit"], "lock_sha256": sha(sdk / "api.lock")}


def validate_nclr_sdk(sdk, lock, std, settings):
    if lock != sdk / "sdk-lock.json" or std != sdk / "std":
        raise ValueError("NCLR lock and WASM std must belong to the configured SDK pack")
    data = json_file(lock)
    if (type(data.get("mod_abi")) is not int or data["mod_abi"] != settings["mod_abi"]
            or data.get("client", {}).get("mod_abi") != settings["mod_abi"]
            or data.get("client", {}).get("source_commit") != settings["launcher_commit"]
            or data.get("sdk", {}).get("upstream_commit") != settings["upstream_commit"]
            or data.get("toolchain", {}).get("commit") != settings["rust_commit"]
            or data.get("toolchain", {}).get("release") != settings["rust"]
            or data.get("build_policy", {}).get("target") != settings["wasm_target"]):
        raise ValueError(f"NCLR lock differs from the WASM target pin: {lock}")
    rust = inside(sdk, "toolchain.txt").read_text(encoding="utf-8-sig")
    if f"host: {settings['rust_host']}" not in rust.splitlines() or settings["rust_commit"] not in rust:
        raise ValueError(f"NCLR toolchain description differs from the target pin: {sdk}")
    for name in ("sdk-tree/crates/horizon-mod-api/Cargo.toml", "tools/check-sdk.ps1",
                 "tools/mod-build.ps1", "tools/verify_mod.py"):
        if not inside(sdk, name).is_file():
            raise ValueError(f"NCLR SDK is missing {name}: {sdk}")
    sdk_api = inside(sdk, "sdk-tree/crates/horizon-mod-api/src/lib.rs").read_text(encoding="utf-8")
    abi = re.search(r"^pub const MOD_ABI: u32 = (\d+);", sdk_api, re.MULTILINE)
    if abi is None or int(abi[1]) != settings["mod_abi"]:
        raise ValueError("NCLR SDK source ABI differs from the lock")
    members = {}
    for member in data["std_members"]:
        name = member["file"]
        if not re.fullmatch(r"[\w.-]+\.wasm", name) or name in members:
            raise ValueError(f"unexpected WASM std member name: {name}")
        path = inside(std, name)
        actual = sha(path)
        if actual != member["sha256"] or path.stat().st_size != member["bytes"]:
            raise ValueError(f"WASM std hash or size mismatch: {path}")
        members[name] = actual
    if set(members) != {"horizon-wasm-std-1.99.1.wasm", "horizon-wasm-std.wasm"}:
        raise ValueError("NCLR lock does not list both expected WASM std members")
    return {"commit": settings["upstream_commit"], "launcher_commit": settings["launcher_commit"],
            "mod_abi": settings["mod_abi"], "lock_sha256": sha(lock), "std": members}


def target_paths(dest, settings):
    paths = {name: inside(dest, name) for name in ("project", "target", "cargo-home", "toolchains")}
    artifact = settings["artifacts_path"]
    if PurePosixPath(artifact) != PurePosixPath("artifacts"):
        raise ValueError("artifact directory must be local to the selected target")
    paths["artifacts"] = inside(dest, artifact)
    for key in ("sdk_path", "sdk_lock_path", "wasm_std_path", "toolchain_path", "build_tool_path"):
        if key in settings:
            paths[key] = inside(dest, settings[key])
    if "toolchain_path" in paths and not paths["toolchain_path"].is_relative_to(paths["toolchains"]):
        raise ValueError("toolchain path must belong to the target's toolchains directory")
    sdk_parent = paths["project"] / ".horizon" if settings["id"] == "horizon" else dest / "sdk"
    if not paths["sdk_path"].is_relative_to(sdk_parent):
        raise ValueError(f"SDK path must belong to {sdk_parent}")
    for key in ("sdk_lock_path", "wasm_std_path", "build_tool_path"):
        if key in paths and not paths[key].is_relative_to(paths["sdk_path"]):
            raise ValueError(f"{key} must belong to the target's SDK")
    if settings["id"] == "horizon" and paths.get("sdk_lock_path") != paths["sdk_path"] / "api.lock":
        raise ValueError("Horizon SDK lock must be the selected SDK's api.lock")
    if settings["id"] == "nclr-native" and ("mod_abi" in settings or "wasm_std_path" in paths):
        raise ValueError("NCLR Native cannot inherit a WASM ABI or std")
    return paths


def sdk_state(dest, settings, horizon_sdk=None, nclr_sdk=None):
    target = settings["id"]
    paths = target_paths(dest, settings)
    sdk = paths["sdk_path"]
    if horizon_sdk is not None and target != "horizon":
        raise ValueError("--horizon-sdk only applies to the Horizon target")
    if nclr_sdk is not None and target != "nclr-wasm":
        raise ValueError("--nclr-sdk only applies to the NCLR WASM target")
    if target == "horizon":
        if horizon_sdk is not None:
            supplied = Path(horizon_sdk).resolve(strict=True)
            validate_horizon_sdk(supplied, settings)
            if sdk.exists() and sdk != supplied:
                raise ValueError(f"existing SDK will not be replaced: {sdk}")
            sdk = supplied
        return validate_horizon_sdk(sdk, settings) if sdk.exists() else None
    if target == "nclr-native":
        return None
    if nclr_sdk is not None and Path(nclr_sdk).resolve(strict=True) != sdk:
        raise ValueError(f"NCLR SDK must already be in this target at {sdk}")
    if sdk.exists():
        return validate_nclr_sdk(sdk, paths["sdk_lock_path"], paths["wasm_std_path"], settings)
    return None


def on_disk(dest):
    files = {}
    for folder, excluded in (("project", LOCAL_PROJECT_DIRS), ("build-inputs", ()), (".cargo", ())):
        for path in walk_files(inside(dest, folder), excluded):
            files[path.relative_to(dest).as_posix()] = sha(path)
    for name in ("target.toml", MANIFEST):
        path = inside(dest, name)
        if path.is_file():
            files[name] = sha(path)
    return files


def legacy_files(dest, target, archive_path, profile_sha=None):
    if archive_path is None or sha(Path(archive_path)) != LEGACY_ZIP_SHA256:
        raise ValueError("legacy staging requires the original, verified 0.2.5 --legacy-baseline ZIP")
    with zipfile.ZipFile(archive_path) as archive:
        original = {name.split("/", 1)[1]: digest(archive.read(name)) for name in archive.namelist()
                    if name.startswith("Horizon-CSL-0.2.5/") and not name.endswith("/")}
    project = {}
    for name, value in original.items():
        if target == "horizon":
            copy = name in PROJECT_FILES[1:] or name.split("/", 1)[0] in {"src", "docs", "assets", "data"}
        else:
            copy = name in {"LICENSE", *(f"src/{name}" for name in CORE_FILES)} or any(name.startswith(f"src/{folder}/") for folder in CORE_DIRS)
        if copy:
            project[f"project/{name}"] = value
    old_rust = {name.removeprefix("project/"): value for name, value in project.items()
                if name.startswith("project/src/") and name.endswith(".rs")}
    if json_file(dest / MANIFEST) != old_rust:
        raise ValueError("legacy Rust inventory differs from the verified archive")
    if target == "horizon":
        for name in LEGACY_HORIZON_LATE_DOCS:
            if not inside(dest, name).exists():
                project.pop(name, None)
    project["target.toml"] = profile_sha or original[f"build-targets/{target}/target.toml"]
    # The previous generator wrote text, so Windows and Linux may differ only by newline.
    cargo = inside(dest, "project/.cargo/config.toml").read_bytes()
    if cargo.replace(b"\r\n", b"\n") != LEGACY_CARGO_CONFIG:
        raise ValueError("legacy Cargo configuration was changed")
    project["project/.cargo/config.toml"] = digest(cargo)
    project[MANIFEST] = sha(dest / MANIFEST)
    return project


def differences(expected, actual):
    return [f"{name} ({'unexpected' if name not in expected else 'missing' if name not in actual else 'changed'})"
            for name in sorted(expected.keys() | actual.keys()) if expected.get(name) != actual.get(name)]


def manifest_hashes(manifest):
    return {name: row["sha256"] for name, row in manifest["files"].items()}


def current_snapshot(dest, target, archive=None, profile_sha=None):
    actual = on_disk(dest)
    if MANIFEST not in actual:
        raise ValueError(f"missing synchronization manifest: {dest / MANIFEST}")
    manifest = json_file(dest / MANIFEST)
    if manifest.get("schema") == 2:
        if manifest["target"] != target:
            raise ValueError("synchronization manifest belongs to another target")
        expected = manifest_hashes(manifest)
        expected[MANIFEST] = actual[MANIFEST]
    else:
        expected = legacy_files(dest, target, archive, profile_sha)
    conflicts = differences(expected, actual)
    if conflicts:
        raise ValueError("staged source conflicts:\n  " + "\n  ".join(conflicts))
    return actual


def copy_inputs(source, temp, inputs):
    result = {}
    for destination, origin in inputs.items():
        src, dst = inside(source, origin), inside(temp, destination)
        before = sha(src)
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dst)
        if before != sha(dst):
            raise ValueError(f"copy hash mismatch: {origin}")
        result[destination] = {"source": origin, "sha256": before}
    cargo = inside(temp, CARGO_CONFIG_PATH)
    cargo.parent.mkdir(parents=True, exist_ok=True)
    cargo.write_bytes(CARGO_CONFIG)
    result[CARGO_CONFIG_PATH] = {"source": None, "sha256": sha(cargo)}
    return result


def assert_source(source, manifest):
    for row in manifest["files"].values():
        if row["source"] is not None and sha(inside(source, row["source"])) != row["sha256"]:
            raise ValueError(f"authoritative source changed: {row['source']}")


@contextmanager
def workspace_lock(dest):
    lock = inside(dest.parent, f".{dest.name}.stage.lock")
    lock.mkdir()
    try:
        yield
    finally:
        lock.rmdir()


def commit_refresh(dest, fresh, backup, previous, desired, sdk_relative):
    """Replace managed files, leaving every SDK/cache/artifact path in place."""
    changed = sorted(name for name in previous.keys() | desired.keys()
                     if name != MANIFEST and previous.get(name) != desired.get(name))
    done = []
    try:
        for name in (*changed, MANIFEST):
            existing = inside(dest, name)
            saved = inside(backup, name)
            if name in previous:
                saved.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(existing, saved)
            if name in desired:
                existing.parent.mkdir(parents=True, exist_ok=True)
                os.replace(inside(fresh, name), existing)
            else:
                existing.unlink()
            done.append(name)
        if on_disk(dest) != desired:
            raise ValueError("post-refresh staged hashes do not match")
        if sdk_relative is not None:
            installed = inside(dest, sdk_relative)
            installed.parent.mkdir(parents=True, exist_ok=True)
            # A new SDK is published only after the source transaction verifies.
            inside(fresh, sdk_relative).rename(installed)
    except Exception:
        for name in reversed(done):
            path = inside(dest, name)
            if name in previous:
                os.replace(inside(backup, name), path)
            else:
                path.unlink()
        raise


def stage(source, workspace, target, sdk=None, *, refresh=False, nclr_sdk=None,
          legacy_baseline=None, legacy_profile_sha256=None):
    source, dest, settings, inputs = read_target(source, workspace, target)
    dest.parent.mkdir(parents=True, exist_ok=True)
    with workspace_lock(dest):
        exists = dest.exists()
        if exists and not refresh:
            raise FileExistsError(f"{dest}; use --refresh to check for staged changes")
        previous = current_snapshot(dest, target, legacy_baseline, legacy_profile_sha256) if exists else {}
        sdk_state(dest, settings, sdk, nclr_sdk)
        with tempfile.TemporaryDirectory(prefix=f".{target}-", dir=dest.parent) as tmp:
            temporary = Path(tmp)
            fresh = temporary / "new"
            for name in ("sdk", "toolchains", "cargo-home", "target", "artifacts", "project"):
                (fresh / name).mkdir(parents=True)
            manifest = {"schema": 2, "source_root": str(source), "target": target,
                        "scope": "native-project" if target == "horizon" else "shared-core-only",
                        "files": copy_inputs(source, fresh, inputs)}
            (fresh / MANIFEST).write_bytes(json_bytes(manifest))
            expected = manifest_hashes(manifest)
            expected[MANIFEST] = sha(fresh / MANIFEST)
            if on_disk(fresh) != expected:
                raise ValueError("temporary staging hashes do not match")
            if exists:
                for change in differences(previous, expected):
                    print(f"{target}: {change}", flush=True)
            sdk_relative = None
            if sdk is not None and not inside(dest, settings["sdk_path"]).exists():
                sdk_relative = settings["sdk_path"]
                into = inside(fresh, sdk_relative)
                supplied = Path(sdk).resolve()
                # Validate links before copy, then verify the full SDK copy independently.
                hashes = {path.relative_to(supplied): sha(path) for path in walk_files(supplied)}
                shutil.copytree(supplied, into)
                if {p.relative_to(into): sha(p) for p in walk_files(into)} != hashes:
                    raise ValueError("Horizon SDK copy differs from its verified source")
                validate_horizon_sdk(into, settings)
            assert_source(source, manifest)
            if exists:
                if on_disk(dest) != previous:
                    raise ValueError("target changed during staging; refresh stopped")
                commit_refresh(dest, fresh, temporary / "previous", previous, expected, sdk_relative)
            else:
                (fresh / "artifacts/SHA256SUMS.txt").touch()
                fresh.rename(dest)
    return dest


def inspect(source, workspace, target, *, preflight=False, environment=None):
    if environment is None:
        environment = os.environ
    source, dest, settings, inputs = read_target(source, workspace, target)
    with workspace_lock(dest):
        current_snapshot(dest, target)
        manifest = json_file(dest / MANIFEST)
        if Path(manifest["source_root"]) != source:
            raise ValueError("staging was created from a different source root")
        expected_origins = {**inputs, CARGO_CONFIG_PATH: None}
        if {name: row["source"] for name, row in manifest["files"].items()} != expected_origins:
            raise ValueError("authoritative source inventory changed; refresh required")
        assert_source(source, manifest)
        paths = target_paths(dest, settings)
        cargo = config(inside(dest, CARGO_CONFIG_PATH))
        cargo_dir = (dest / cargo["build"]["target-dir"]).resolve()
        if cargo_dir != paths["target"]:
            raise ValueError("Cargo target-dir belongs to a different destination")
        for name in ("project", "cargo-home", "toolchains", "target", "artifacts"):
            if not paths[name].is_dir():
                raise ValueError(f"missing target directory: {paths[name]}")
        sdk = sdk_state(dest, settings)
        blockers = []
        if sdk is None:
            blockers.append("verified target SDK is unavailable")
        if "toolchain_path" not in paths or not paths["toolchain_path"].is_file():
            blockers.append("target-local rustc is unavailable")
        if "build_tool_path" in paths and not paths["build_tool_path"].is_file():
            blockers.append("verified NCLR SDK build tool is unavailable")
        if target != "horizon":
            blockers.append("target has shared Core staging only; no verified launcher adapter manifest")
        for env, key in (("CARGO_HOME", "cargo-home"), ("CARGO_TARGET_DIR", "target"),
                         ("CARGO_BUILD_TARGET_DIR", "target"), ("CARGO_BUILD_BUILD_DIR", "target")):
            if value := environment.get(env):
                if not Path(value).is_absolute() or Path(value).resolve() != paths[key]:
                    blockers.append(f"{env} is set outside the selected target")
            elif preflight and env == "CARGO_HOME":
                blockers.append("set CARGO_HOME explicitly for the selected target")
        if (value := environment.get("RUSTUP_HOME")) and (
                not Path(value).is_absolute() or not Path(value).resolve().is_relative_to(paths["toolchains"])):
            blockers.append("RUSTUP_HOME is set outside the selected target")
        for env in ("RUSTC", "CARGO_BUILD_RUSTC"):
            if (value := environment.get(env)) and (
                    not Path(value).is_absolute() or Path(value).resolve() != paths.get("toolchain_path")):
                blockers.append(f"{env} is set outside the selected target")
        if preflight and (rustc := paths.get("toolchain_path")) and rustc.is_file():
            result = subprocess.run([rustc, "-vV"], capture_output=True, text=True, timeout=15, check=False)
            version = dict(line.split(": ", 1) for line in result.stdout.splitlines() if ": " in line)
            if (result.returncode != 0 or version.get("release") != settings["rust"]
                    or version.get("host") != settings["rust_host"]
                    or (settings.get("rust_commit") and version.get("commit-hash") != settings["rust_commit"])):
                blockers.append("rustc host, release or commit differs from the selected target pin")
        return {"target": target, "source_sync": "match", "scope": manifest["scope"],
                "source_root": str(source), "target_root": str(dest),
                "source_manifest": str(dest / MANIFEST), "tracked_files": len(manifest["files"]),
                "paths": {key: str(path) for key, path in paths.items()},
                "sdk": sdk, "preflight_run": preflight, "build_ready": not blockers, "build_blockers": blockers}


def workspace_version(pin):
    match = re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:\+compat\.([1-9][0-9]*))?", pin)
    if not match:
        raise ValueError(f"unsupported workspace version: {pin!r}")
    return ".".join(part for part in match.groups() if part is not None)


def workspace_name(version):
    # Keep the established product series. Dotted names avoid collisions for other series.
    if re.fullmatch(r"0\.2\.(?:5|6(?:\.[1-9][0-9]*)?)", version):
        return "v" + version.replace(".", "")
    return "v" + version


def validate_windows_layout(source, workspace):
    version = workspace_version(config(WINDOWS_SOURCE / "horizon-mod.toml")["version"])
    expected = WINDOWS_WORK_ROOT / workspace_name(version) / "targets"
    if Path(source).resolve(strict=True) != WINDOWS_SOURCE or Path(workspace).resolve() != expected:
        raise ValueError(f"preflight requires {WINDOWS_SOURCE} and {expected}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=TARGETS)
    parser.add_argument("workspace", type=Path, help="root of the isolated target directories")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--refresh", action="store_true")
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--preflight", action="store_true")
    parser.add_argument("--horizon-sdk", type=Path, help="existing official SDK to copy only if the target has none")
    parser.add_argument("--nclr-sdk", type=Path, help="verify the existing SDK in the configured NCLR WASM directory")
    parser.add_argument("--legacy-baseline", type=Path, help="original 0.2.5 ZIP for a one-time legacy manifest upgrade")
    parser.add_argument("--legacy-profile-sha256", help="approved SHA-256 of a previously updated legacy target.toml")
    args = parser.parse_args()
    try:
        if os.name == "nt":
            validate_windows_layout(ROOT, args.workspace)
        if args.check or args.preflight:
            if args.horizon_sdk or args.nclr_sdk or args.legacy_baseline or args.legacy_profile_sha256:
                raise ValueError("check and preflight use existing target paths only")
            result = inspect(ROOT, args.workspace, args.target, preflight=args.preflight)
            print(json.dumps(result, ensure_ascii=False, indent=2))
            return int(args.preflight and not result["build_ready"])
        print(stage(ROOT, args.workspace, args.target, args.horizon_sdk, refresh=args.refresh,
                    nclr_sdk=args.nclr_sdk, legacy_baseline=args.legacy_baseline,
                    legacy_profile_sha256=args.legacy_profile_sha256))
        return 0
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        parser.exit(1, f"stage: {error}\n")


if __name__ == "__main__":
    raise SystemExit(main())
