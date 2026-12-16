"""Append released Vermod .crate files to the project's sparse Cargo index."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile

CRATES_IO = "https://github.com/rust-lang/crates.io-index"
DOWNLOAD = "https://github.com/querygraph/vermod/releases/download/v{version}/{crate}-{version}.crate"


def dependency(dep):
    if dep["source"] != "registry+" + CRATES_IO or dep["rename"]:
        raise ValueError(f"expected an unrenamed crates.io dependency: {dep['name']}")
    return dict(name=dep["name"], req=dep["req"], features=dep["features"],
                optional=dep["optional"], default_features=dep["uses_default_features"],
                target=dep["target"], kind=dep["kind"] or "normal", registry=CRATES_IO)


def entry(archive):
    # Parse the normalized manifest that Cargo actually shipped.
    with tempfile.TemporaryDirectory() as temp, tarfile.open(archive) as tree:
        manifest = tree.extractfile(archive.stem + "/Cargo.toml")
        Path(temp, "Cargo.toml").write_bytes(manifest.read())
        data = subprocess.check_output(
            ["cargo", "metadata", "--no-deps", "--format-version=1"], cwd=temp)
        package, = json.loads(data)["packages"]
    name = package["name"]
    version = package["version"]
    if name not in {"vermod", "vermod-build"} or archive.stem != f"{name}-{version}":
        raise ValueError(f"unexpected archive: {archive}")
    return dict(name=name, vers=version, deps=list(map(dependency, package["dependencies"])),
                cksum=hashlib.sha256(archive.read_bytes()).hexdigest(),
                features=package["features"], yanked=False, links=package["links"],
                rust_version=package["rust_version"])


def append(root, record):
    index = root / "ve/rm" / record["name"]
    index.parent.mkdir(parents=True, exist_ok=True)
    if index.exists():
        for line in index.read_text().splitlines():
            old = json.loads(line)
            if old["vers"] == record["vers"]:
                if old != record:
                    raise ValueError(f"refusing to replace {index.name} {old['vers']}")
                return
    with index.open("a") as stream:
        print(json.dumps(record, separators=(",", ":")), file=stream)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("index", type=Path)
    parser.add_argument("archives", type=Path, nargs="+")
    args = parser.parse_args()
    records = [entry(archive) for archive in args.archives]
    args.index.mkdir(parents=True, exist_ok=True)
    (args.index / "config.json").write_text(json.dumps({"dl": DOWNLOAD}) + "\n")
    for record in records:
        append(args.index, record)
