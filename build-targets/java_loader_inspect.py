"""Inspect Java CSL Plugins archives as data. Never loads a class or extracts files."""
import argparse
import hashlib
import json
import re
import zipfile
from pathlib import Path

SERVICE = "META-INF/services/customskinloader.plugin.ICustomSkinLoaderPlugin"
MAX_ARCHIVE = 32 * 1024 * 1024
MAX_ENTRIES = 4096
MAX_RESOURCE = 1024 * 1024
MAX_SERVICE = 64 * 1024
JAVA_NAME = re.compile(r"[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*", re.ASCII)


def inspect_archive(path: Path, resources=(), export_provider=None):
    if path.suffix.lower() not in {".jar", ".zip"} or not path.is_file():
        raise ValueError("expected a JAR or ZIP file")
    with path.open("rb") as source:
        data = source.read(MAX_ARCHIVE + 1)
    if len(data) > MAX_ARCHIVE:
        raise ValueError("archive size limit exceeded")
    from io import BytesIO
    with zipfile.ZipFile(BytesIO(data)) as archive:
        entries = archive.infolist()
        if len(entries) > MAX_ENTRIES:
            raise ValueError("archive entry limit exceeded")
        names = {}
        for entry in entries:
            name = entry.filename
            if name in names:
                raise ValueError("duplicate archive entry")
            names[name] = entry

        def read_entry(name, limit):
            entry = names.get(name)
            if entry is None or entry.is_dir():
                raise ValueError(f"missing entry: {name}")
            if entry.file_size > limit:
                raise ValueError(f"entry limit exceeded: {name}")
            with archive.open(entry) as stream:
                content = stream.read(limit + 1)
            if len(content) > limit or len(content) != entry.file_size:
                raise ValueError(f"invalid entry length: {name}")
            return content

        providers = []
        if SERVICE in names:
            for line in read_entry(SERVICE, MAX_SERVICE).decode("utf-8").splitlines():
                name = line.partition("#")[0].strip()
                if not name:
                    continue
                if not JAVA_NAME.fullmatch(name):
                    raise ValueError("invalid service provider name")
                if not any(p["class"] == name for p in providers):
                    providers.append({
                        "class": name,
                        "class_present": name.replace(".", "/") + ".class" in names,
                    })

        if len(resources) > 16:
            raise ValueError("at most 16 resources per inspection")
        resource_info = {}
        for name in resources:
            payload = read_entry(name, MAX_RESOURCE)
            resource_info[name] = {
                "size": len(payload),
                "sha256": hashlib.sha256(payload).hexdigest(),
            }
        if export_provider is not None:
            # Explicit migration of data written for Horizon CSL's existing
            # descriptor contract. Export only this fixed resource, never code.
            descriptor = read_entry("META-INF/horizon-csl/provider.json", 16 * 1024)
            value = json.loads(descriptor)
            if not isinstance(value, dict) or type(value.get("schema")) is not int or value["schema"] != 1:
                raise ValueError("expected a schema 1 Provider descriptor")
            if export_provider.suffix.lower() != ".json":
                raise ValueError("Provider export destination must end in .json")
            with export_provider.open("xb") as output:
                output.write(descriptor)
        return {
            "file": path.name,
            "sha256": hashlib.sha256(data).hexdigest(),
            "service_providers": providers,
            "resources": resource_info,
            "execution": "unsupported",
        }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archives", nargs="+", type=Path)
    parser.add_argument("--resource", action="append", default=[])
    parser.add_argument("--export-provider", type=Path,
                        help="export an explicit schema 1 Provider resource without overwriting")
    args = parser.parse_args()
    if args.export_provider is not None and len(args.archives) != 1:
        parser.error("--export-provider requires exactly one archive")
    failed = False
    for path in args.archives:
        try:
            report = inspect_archive(path, args.resource, args.export_provider)
        except (OSError, ValueError, RuntimeError, zipfile.BadZipFile,
                NotImplementedError, UnicodeError) as exc:
            report = {"file": path.name, "error": str(exc)}
            failed = True
        print(json.dumps(report, ensure_ascii=True))
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
