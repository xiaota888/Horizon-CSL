"""Compile and execute the fixed, locally authored SPI fixture archives."""
from base64 import b64decode
from hashlib import sha256
from os import pathsep
from pathlib import Path
from sys import platform
from tempfile import TemporaryDirectory
import argparse
import subprocess
import zipfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--java-source", type=Path, required=True, help="pinned Java CSL v15.1 Common source directory")
parser.add_argument("--libraries", type=Path, required=True, help="Minecraft Java library directory")
parser.add_argument("--output", type=Path, required=True, help="directory for generated test archives")
args = parser.parse_args()
fixture = Path(__file__).resolve().parent
artifacts = (args.output / ("windows" if platform == "win32" else "linux")).resolve()
artifacts.mkdir(parents=True, exist_ok=True)
java = args.java_source.resolve(strict=True)
libraries = args.libraries.resolve(strict=True)
dependencies = [
    libraries / "com/mojang/authlib/10.0.77/authlib-10.0.77.jar",
    next(libraries.glob("com/google/guava/guava/*/guava-*.jar")),
    libraries / "org/apache/commons/commons-lang3/3.20.0/commons-lang3-3.20.0.jar",
]
service = "META-INF/services/customskinloader.plugin.ICustomSkinLoaderPlugin"


def run(args, timeout=30):
    return subprocess.run([str(part) for part in args], capture_output=True,
                          text=True, timeout=timeout)


def check(args):
    result = run(args)
    print(result.stdout + result.stderr, end="", flush=True)
    result.check_returncode()


with TemporaryDirectory(dir=artifacts, prefix="java-spi-") as directory:
    work = Path(directory)
    api, extension = work / "api", work / "extension"
    api.mkdir()
    extension.mkdir()
    stubs = {
        "ModelManager0.java": """package customskinloader.profile;
public class ModelManager0 { public enum Model { SKIN_DEFAULT, SKIN_SLIM, CAPE, ELYTRA } }""",
        "CustomSkinLoader.java": """package customskinloader;
public class CustomSkinLoader {
    public static final java.util.logging.Logger logger = java.util.logging.Logger.getLogger("spi-fixture");
}""",
        "PluginLoader.java": """package customskinloader.plugin;
public class PluginLoader { public static final ICustomSkinLoaderPlugin[] PLUGINS = {}; }""",
    }
    for file, content in stubs.items():
        (work / file).write_text(content, encoding="utf-8")
    classpath = pathsep.join(map(str, (api, *dependencies)))
    check(["javac", "-encoding", "UTF-8", "-cp", classpath, "-d", api,
           java / "customskinloader/plugin/ICustomSkinLoaderPlugin.java",
           java / "customskinloader/config/SkinSiteProfile.java",
           java / "customskinloader/loader/ProfileLoader.java",
           java / "customskinloader/profile/UserProfile.java",
           *(work / file for file in stubs), fixture / "SpiWorker.java"])
    check(["javac", "-encoding", "UTF-8", "-cp", classpath, "-d", extension, fixture / "WorkerDemo.java", fixture / "WorkerChild.java"])

    def invoke(archive, player, digest, timeout=10):
        return run(["java", "-Xmx64m", "-Djava.io.tmpdir=" + str(work), "-cp", classpath, "SpiWorker", "1",
                    work, archive, digest, "00000000-0000-0000-0000-000000000001", player],
                   timeout=timeout)

    for suffix in ("jar", "zip"):
        archive = artifacts / f"trusted-fixture.{suffix}"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as package:
            for compiled in sorted(extension.rglob("*.class")):
                package.write(compiled, compiled.relative_to(extension).as_posix())
            package.writestr(service, "# compiled fixture\nfixture.WorkerDemo\nfixture.WorkerDemo\n")
            package.writestr("fixture/textures.txt", "https://example.invalid/")
        digest = sha256(archive.read_bytes()).hexdigest()
        success = invoke(archive, "Alice", digest)
        success.check_returncode()
        protocol, status, provider, priority, kind, skin, cape, elytra, model = success.stdout.strip().split("\t")
        assert (protocol, status, priority, cape, elytra) == ("SPI1", "ok", "321", "-", "-")
        assert [b64decode(value).decode() for value in (provider, kind, skin, model)] == [
            "Fixture", "Fixture", "https://example.invalid/Alice.png", "slim"]
        assert not list(work.glob("spi-*.jar"))
        print(f"{suffix}: {digest} ServiceLoader init, priority, resource, callback, cleanup passed")
        absent = invoke(archive, "Absent", digest)
        assert absent.returncode == 0 and absent.stdout.strip() == "SPI1\tabsent"
        failure = invoke(archive, "Failure", digest)
        assert failure.returncode != 0 and "fixture callback failure" in failure.stderr
        print(f"{suffix}: original callback failure:\n{failure.stderr}", end="")
        denied = invoke(archive, "Alice", "0" * 64)
        assert denied.returncode != 0 and "approved digest mismatch" in denied.stderr
        assert not list(work.glob("spi-*.jar"))
        assert invoke(archive, "Alice", digest).returncode == 0
        print(f"{suffix}: absent, failure isolation, unapproved digest, restart passed")

    forbidden = artifacts / "manifest-dependency.jar"
    with zipfile.ZipFile(forbidden, "w") as package:
        package.writestr("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\r\nClass-Path: extra.jar\r\n\r\n")
    refusal = invoke(forbidden, "Alice", sha256(forbidden.read_bytes()).hexdigest())
    assert refusal.returncode != 0 and "implicit manifest dependencies" in refusal.stderr
    print("manifest Class-Path dependency refused")
    try:
        invoke(archive, "Slow", digest, timeout=3)
    except subprocess.TimeoutExpired:
        print("timeout: parent terminated the slow fixture JVM")
    else:
        raise AssertionError("slow callback exceeded configured timeout without termination")
    assert invoke(archive, "Alice", digest).returncode == 0
