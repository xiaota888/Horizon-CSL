"""Build a local JDK 21 Worker kit from the pinned Java CSL sources and game libraries."""
from hashlib import sha256
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import zipfile

HERE = Path(__file__).resolve().parent
SERVICE = "META-INF/services/customskinloader.plugin.ICustomSkinLoaderPlugin"
JAVA_API = [
    "plugin/ICustomSkinLoaderPlugin.java",
    "config/SkinSiteProfile.java",
    "loader/ProfileLoader.java",
    "profile/UserProfile.java",
]
SHIMS = {
    "ModelManager0.java": """package customskinloader.profile;
public class ModelManager0 { public enum Model { SKIN_DEFAULT, SKIN_SLIM, CAPE, ELYTRA } }""",
    "CustomSkinLoader.java": """package customskinloader;
public class CustomSkinLoader {
    public static final java.util.logging.Logger logger = java.util.logging.Logger.getLogger("csl-worker");
}""",
    "PluginLoader.java": """package customskinloader.plugin;
public class PluginLoader { public static final ICustomSkinLoaderPlugin[] PLUGINS = {}; }""",
}


def run(*args):
    subprocess.run([str(arg) for arg in args], check=True, timeout=60)


def sha(path):
    return sha256(path.read_bytes()).hexdigest()


def pack(output, classes, resources=None):
    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as jar:
        files = {p.relative_to(classes).as_posix(): p.read_bytes()
                 for p in classes.rglob("*.class")}
        files.update(resources or {})
        for name, data in sorted(files.items()):
            entry = zipfile.ZipInfo(name)
            entry.compress_type = zipfile.ZIP_DEFLATED
            jar.writestr(entry, data)


def build(args):
    output = args.output.resolve()
    kit = output / "JavaWorker"
    kit.mkdir(parents=True, exist_ok=True)
    dependencies = {
        "authlib.jar": "com/mojang/authlib/10.0.77/authlib-10.0.77.jar",
        "guava.jar": "com/google/guava/guava/33.6.0-jre/guava-33.6.0-jre.jar",
        "commons-lang3.jar": "org/apache/commons/commons-lang3/3.20.0/commons-lang3-3.20.0.jar",
    }
    javac = shutil.which("javac")
    if not javac:
        raise SystemExit("JDK 21 javac is required on PATH")
    version = subprocess.check_output([javac, "-version"], timeout=10, text=True).strip()
    print(version, flush=True)
    if not (version == "javac 21" or version.startswith("javac 21.")):
        raise SystemExit("JDK 21 is required")
    for name, path in dependencies.items():
        shutil.copyfile(args.libraries / path, kit / name)
    classpath = os.pathsep.join(str(kit / name) for name in dependencies)
    with TemporaryDirectory(dir=output, prefix="compile-") as tmp:
        work = Path(tmp)
        api = work / "api"
        api.mkdir()
        for name, source in SHIMS.items():
            (work / name).write_text(source, encoding="utf-8")
        run(javac, "--release", "21", "-encoding", "UTF-8", "-cp", classpath, "-d", api,
            *(args.java_source / "customskinloader" / path for path in JAVA_API),
            *(work / name for name in SHIMS), HERE / "SpiWorker.java", HERE / "SpiSession.java")
        pack(kit / "worker.jar", api)
        if args.fixtures:
            build_fixtures(output, work, javac, api, classpath)
    order = ("worker.jar", *dependencies)
    write_json(kit / "approved.json", {"schema": 1, "sha256": [sha(kit / name) for name in order]})
    for name in order:
        print(f"{sha(kit / name)}  JavaWorker/{name}")
    print("Worker kit built for local installation")


def write_json(path, content):
    path.write_text(json.dumps(content, indent=2) + "\n", encoding="utf-8")


def build_fixtures(output, work, javac, api, classpath):
    classes = work / "provider"
    classes.mkdir()
    run(javac, "--release", "21", "-encoding", "UTF-8", "-cp", os.pathsep.join((str(api), classpath)),
        "-d", classes, HERE / "WorkerDemo.java", HERE / "WorkerChild.java")
    providers = output / "JavaProviders"
    providers.mkdir(exist_ok=True)
    resources = {SERVICE: b"fixture.WorkerDemo\nfixture.WorkerDemo\n",
                 "fixture/textures.txt": b"https://example.invalid/",
                 "fixture/large.bin": b"x" * (64 * 1024 + 1)}
    for id, suffix, overrides in (
        ("first", "jar", {}),
        ("second", "zip", {"fixture/binary.bin": bytes(range(256))}),
        ("discovery", "zip", {"fixture/discovery": b"1"}),
        ("init-failure", "jar", {"fixture/init-failure": b"1"}),
        ("discovery-failure", "zip", {SERVICE: b"fixture.Missing\n"}),
        ("implicit-dependency", "jar", {
            "META-INF/MANIFEST.MF": b"Manifest-Version: 1.0\r\nClass-Path: extra.jar\r\n\r\n",
        }),
    ):
        archive = providers / f"{id}.{suffix}"
        pack(archive, classes, resources | overrides)
        write_json(providers / f"{id}.json", {"schema": 1, "format": suffix, "sha256": sha(archive)})
        print(f"{sha(archive)}  JavaProviders/{archive.name}")
    locked = work / "locked"
    locked.mkdir()
    run(javac, "--release", "21", "-d", locked, HERE / "LockedHelper.java")
    pack(output / "locked-dependency.jar", locked)
    helper_v2 = work / "helper-v2"
    helper_v2.mkdir()
    original = (HERE / "LockedHelper.java").read_text(encoding="utf-8")
    updated = original.replace("https://example.invalid/locked-", "https://example.invalid/locked-v2-")
    if updated == original:
        raise RuntimeError("dependency fixture prefix missing")
    source_v2 = helper_v2 / "LockedHelper.java"
    source_v2.write_text(updated, encoding="utf-8")
    run(javac, "--release", "21", "-d", helper_v2, source_v2)
    pack(output / "locked-dependency-v2.jar", helper_v2)
    resources_only = work / "resources-only"
    resources_only.mkdir()
    pack(output / "dependency-metadata.jar", resources_only, {"version.txt": b"metadata v2"})
    for stage in (
        "process-start", "before-hello", "after-hello", "register", "after-register",
        "init", "after-init", "before-health", "health", "after-health", "first-profile",
    ):
        pack(output / f"migration-{stage}.jar", resources_only,
             {"fixture/migration-stage": stage.encode("ascii")})
    for name, extra in (
        ("locked", {"fixture/locked": b"1"}),
        ("init-timeout", {"fixture/init-timeout": b"1"}),
        ("init-crash", {"fixture/init-crash": b"1"}),
    ):
        pack(output / f"{name}.jar", classes, resources | extra)
    pack(output / "dependency-conflict.jar", locked, {"conflict.txt": b"second class owner"})
    fault = work / "fault"
    fault.mkdir()
    run(javac, "--release", "21", "-d", fault, HERE / "FaultySession.java")
    pack(output / "faulty-worker.jar", fault)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--java-source", type=Path, required=True)
    parser.add_argument("--libraries", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--fixtures", action="store_true", help="also build locally authored test fixtures")
    build(parser.parse_args())
