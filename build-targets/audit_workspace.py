"""Audit a versioned staging workspace and its protected delivery baseline."""
import argparse
import os
from pathlib import Path
import re
import zipfile

from stage import (LEGACY_ZIP_SHA256, ROOT, TARGETS, workspace_name, workspace_version, current_snapshot, MANIFEST, config, differences,
                   digest, inspect, inside, json_bytes, json_file, sha, validate_windows_layout,
                   walk_files)


RELEASE = "outputs/Horizon-CSL-0.2.5"
CORE_MANIFESTS = {"Cargo.toml", "Cargo.lock", "horizon-mod.toml", "LICENSE", "NOTICE",
                  "THIRD_PARTY_NOTICES.md"}


def hashes(root, prefix=None):
    return {path.relative_to(prefix or root).as_posix(): sha(path) for path in walk_files(root)}


def require_match(label, expected, actual):
    changed = differences(expected, actual)
    if changed:
        raise ValueError(f"{label}:\n  " + "\n  ".join(changed))


def verify_release(source, baseline):
    expected = baseline["protected_outputs"]
    require_match("protected outputs differ from the before snapshot", expected,
                  hashes(source / "outputs", source))
    archive = inside(source, f"{RELEASE}/Horizon-CSL-0.2.5-source.zip")
    if sha(archive) != LEGACY_ZIP_SHA256:
        raise ValueError("source ZIP is not the verified 0.2.5 release")
    with zipfile.ZipFile(archive) as release:
        original = {}
        for entry in release.infolist():
            if entry.is_dir():
                continue
            name = entry.filename.removeprefix("Horizon-CSL-0.2.5/")
            if name in CORE_MANIFESTS or name.startswith("src/"):
                original[name] = digest(release.read(entry))
    actual = hashes(source / "src", source)
    actual.update({name: sha(inside(source, name)) for name in CORE_MANIFESTS})
    require_match("Rust source or release manifests differ from the ZIP", original, actual)
    return {
        "protected_output_count": len(expected),
        "release_source_files": len(original),
        "rust_source_files": sum(name.startswith("src/") for name in original),
        "release_artifacts": {Path(name).name: {"sha256": value, "bytes": inside(source, name).stat().st_size}
                              for name, value in expected.items()
                              if name.startswith(f"{RELEASE}/") and name.endswith((".hmod", ".zip"))},
    }


def inspect_targets(source, targets):
    results = {}
    for name in TARGETS:
        target = targets / name
        environment = {**os.environ, "CARGO_HOME": str(target / "cargo-home"),
                       "CARGO_TARGET_DIR": str(target / "target")}
        results[name] = inspect(source, targets, name, preflight=True, environment=environment)
    for key in ("project", "cargo-home", "target", "toolchains", "artifacts", "sdk_path"):
        directories = [Path(row["paths"][key]) for row in results.values()]
        for index, directory in enumerate(directories):
            if any(directory.is_relative_to(other) or other.is_relative_to(directory)
                   for other in directories[index + 1:]):
                raise ValueError(f"targets share the same {key}: {directory}")
    return results


def test_result(log):
    output = log.read_text(encoding="utf-8-sig")
    count = re.search(r"^Ran (\d+) tests? in ", output, re.MULTILINE)
    status = output.strip().splitlines()[-1]
    if count is None or status != "OK":
        raise ValueError(f"no clean unittest run recorded in {log}")
    return {"log": str(log), "passed": int(count[1]), "failures": 0, "errors": 0, "skipped": 0}


def audit(source, workspace, sdk_archive):
    if workspace.name != "v025" or config(source / "horizon-mod.toml")["version"] != "0.2.5":
        raise ValueError("legacy audit only accepts a 0.2.5 workspace")
    reports = (workspace / "reports").resolve(strict=True)
    baseline_path = reports / "workspace-before.json"
    baseline = json_file(baseline_path)
    release = verify_release(source, baseline)
    results = inspect_targets(source, workspace / "targets")
    sdk_original = Path(baseline["original_horizon_sdk"])
    sdk_installed = Path(results["horizon"]["paths"]["sdk_path"])
    official = hashes(sdk_original)
    if not official:
        raise ValueError("the original Horizon SDK is empty")
    require_match("official Horizon SDK copy", official, hashes(sdk_installed))
    results["horizon"]["sdk"].update({"verified_against": str(sdk_original), "files": len(official),
                                      "tree_sha256": digest(json_bytes(official))})
    if sdk_archive:
        actual = sha(sdk_archive)
        profile = inside(source, "build-targets/nclr-wasm/target.toml")
        if actual != config(profile)["sdk_archive_sha256"]:
            raise ValueError("NCLR SDK archive differs from its pinned SHA-256")
        results["nclr-wasm"]["sdk"]["archive"] = {"path": str(sdk_archive), "sha256": actual,
                                                   "bytes": sdk_archive.stat().st_size}
    nclr_log = reports / "workspace-nclr-sdk.log"
    if "ok: SDK tree matches " not in nclr_log.read_text(encoding="utf-8-sig"):
        raise ValueError(f"no successful NCLR SDK check recorded in {nclr_log}")
    results["nclr-wasm"]["sdk"]["check_sdk_log"] = str(nclr_log)
    tests = test_result(reports / "workspace-tests.log")
    report = {"source_root": str(source), "workspace_root": str(workspace), "targets": results,
              "before_snapshot": {"path": str(baseline_path), "sha256": sha(baseline_path)},
              "integrity": release, "unittest": tests, "native_or_wasm_rebuilt": False}

    lines = ["Horizon CSL 0.2.5 工作区核验", f"权威源码 {source}", f"构建工作区 {workspace}",
             f"受保护交付 {release['protected_output_count']} 个文件 SHA-256 一致",
             f"Rust 源码 {release['rust_source_files']} 个文件与正式源码 ZIP 一致",
             f"工作区测试 {tests['passed']} 通过，0 失败，0 错误，0 跳过", f"测试日志 {tests['log']}"]
    for name, row in results.items():
        lines.extend(["", f"[{name}] {row['target_root']}",
                      f"同步一致，{row['tracked_files']} 个条目，范围 {row['scope']}",
                      f"同步清单 {row['source_manifest']}"])
        lines.extend(f"{key} = {value}" for key, value in row["paths"].items())
        lines.append(f"SDK {'校验通过' if row['sdk'] else '待验证'}，路径预检 {'通过' if row['build_ready'] else '待处理'}")
        if row["sdk"]:
            lines.append(f"SDK lock SHA-256 {row['sdk']['lock_sha256']}")
        lines.extend(f"待处理 {item}" for item in row["build_blockers"])
    lines.extend(["", "本轮为工作区核验，未执行 Native/WASM 构建或重新打包。"])
    (reports / "workspace-source-integrity.json").write_bytes(json_bytes(report))
    (reports / "workspace-layout.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))


def verify_history(source, records, version):
    if not isinstance(records, dict) or not records:
        raise ValueError("empty protected history")
    current = hashes(source / "outputs", source)
    # Only the current delivery can legitimately appear after the snapshot.
    prefix = f"outputs/Horizon-CSL-{version}/"
    actual = {name: value for name, value in current.items() if name in records or not name.startswith(prefix)}
    require_match("historical delivery", records, actual)
    return len(actual)


def current_audit(source, workspace, baseline_version, records_path, sdk_reference, nclr):
    pin = config(source / "horizon-mod.toml")["version"]
    version = workspace_version(pin)
    if config(source / "Cargo.toml")["package"]["version"] != pin:
        raise ValueError("project versions differ")
    validate_windows_layout(source, workspace / "targets")
    if not re.fullmatch(r"[0-9]+(?:\.[0-9]+){2,3}", baseline_version) or baseline_version == version:
        raise ValueError("invalid comparison version")
    name = f"Horizon-CSL-{baseline_version}"
    baseline = inside(source, f"outputs/{name}/{name}-source.zip")
    records = json_file(records_path)
    count = verify_history(source, records, version)
    if records.get(baseline.relative_to(source).as_posix()) != sha(baseline):
        raise ValueError("unprotected baseline ZIP")
    with zipfile.ZipFile(baseline) as archive:
        original = {k.removeprefix(name+"/"): digest(archive.read(k)) for k in archive.namelist() if not k.endswith("/")}
    saved_targets = {}
    historical = workspace.parent / workspace_name(baseline_version) / "targets"
    if historical.exists():
        for target in TARGETS:
            directory = historical / target
            current_snapshot(directory, target)
            manifest = json_file(directory / MANIFEST)
            for row in manifest["files"].values():
                origin = row["source"]
                if origin is not None and original.get(origin) != row["sha256"]:
                    raise ValueError(f"historical {target} disagrees with baseline ZIP: {origin}")
            saved_targets[target] = {"verified_files":len(manifest["files"]),
                                     "manifest_sha256":sha(directory / MANIFEST)}
    current = {name: sha(inside(source, name)) for name in original if inside(source, name).is_file()}
    for folder in ("src", "docs", "build-targets", "assets", "data"):
        for file in (source / folder).rglob("*"):
            if file.is_file() and "__pycache__" not in file.parts and file.suffix != ".pyc":
                current[file.relative_to(source).as_posix()] = sha(file)
    targets = inspect_targets(source, workspace / "targets")
    installed = Path(targets["horizon"]["paths"]["sdk_path"])
    sdk = hashes(sdk_reference)
    if not sdk or installed.resolve() == sdk_reference.resolve():
        raise ValueError("supply an independent SDK reference")
    require_match("official Horizon SDK", sdk, hashes(installed))
    if nclr and sha(nclr) != config(source / "build-targets/nclr-wasm/target.toml")["sdk_archive_sha256"]:
        raise ValueError("NCLR SDK archive checksum mismatch")
    return {"version":version, "semver":pin, "source":str(source), "workspace":str(workspace),
            "history_files":count,"history_manifest_sha256":sha(records_path),
            "baseline_zip_sha256":sha(baseline),"baseline_staging":saved_targets,"changes_from_baseline":differences(original,current),
            "sdk_files":len(sdk),"sdk_tree_sha256":digest(json_bytes(sdk)),
            "nclr_archive_sha256":sha(nclr) if nclr else None, "targets":targets}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=ROOT)
    parser.add_argument("--workspace", required=True, type=Path)
    parser.add_argument("--baseline-version")
    parser.add_argument("--history-manifest", type=Path)
    parser.add_argument("--sdk-reference", type=Path)
    parser.add_argument("--output", default="workspace-audit.json")
    parser.add_argument("--nclr-archive", type=Path)
    parser.add_argument("--legacy-025", action="store_true", help="original 0.2.5 before-snapshot workflow only")
    args = parser.parse_args()
    try:
        source, workspace = args.source.resolve(strict=True), args.workspace.resolve(strict=True)
        if args.legacy_025:
            if config(source / "horizon-mod.toml")["version"] != "0.2.5" or workspace.name != "v025":
                raise ValueError("legacy audit requires original 0.2.5 source and workspace")
            audit(source, workspace, args.nclr_archive)
        else:
            if not (args.baseline_version and args.sdk_reference and args.history_manifest):
                parser.error("supply --baseline-version, --history-manifest and --sdk-reference")
            if not re.fullmatch(r"[A-Za-z0-9_-]+\.json", args.output):
                raise ValueError("--output must be a JSON filename under reports")
            result = current_audit(source, workspace, args.baseline_version, args.history_manifest,
                                   args.sdk_reference, args.nclr_archive)
            output = inside(workspace, "reports/" + args.output)
            with output.open("xb") as file:
                file.write(json_bytes(result))
            print(output)
    except (OSError, ValueError, KeyError) as error:
        parser.exit(1, f"audit: {error}\n")
