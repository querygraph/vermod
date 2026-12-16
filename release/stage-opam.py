"""Create the opam source tarball and its checksummed repository entry from HEAD."""
import argparse
import gzip
from hashlib import sha256, sha512
from io import BytesIO
from pathlib import Path
import re
import subprocess
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args])


def add_tree(archive, prefix, repo, rev, *paths):
    data = git(repo, "archive", "--format=tar", rev, *paths)
    with tarfile.open(fileobj=BytesIO(data)) as tree:
        for member in tree:
            if member.isdir():
                continue
            if not member.isfile():
                raise ValueError(f"unexpected git entry {member.name}")
            contents = tree.extractfile(member)
            if member.name in {"release/vermod.opam", "release/vermod.install"}:
                member.name = Path(member.name).name
            member.name = prefix + "/" + member.name
            member.pax_headers.clear()
            archive.addfile(member, contents)


def stage(destination, leanox):
    rev = git(ROOT, "rev-parse", "HEAD").decode().strip()

    def read(name):
        return git(ROOT, "show", f"{rev}:{name}").decode()

    version = tomllib.loads(read("vermod/Cargo.toml"))["package"]["version"]
    pin, = re.findall(r"^LEANOX_REV := ([0-9a-f]{40})$", read("Makefile"), re.M)
    if f'const LEANOX: &str = "{pin}"' not in read("vermod-build/src/lib.rs"):
        raise ValueError("LeanOx pins differ")
    prefix = f"vermod-{version}"
    destination.mkdir(parents=True, exist_ok=True)
    source = destination / f"{prefix}.tar.gz"
    with source.open("xb") as raw, gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=0) as stream:
        with tarfile.open(fileobj=stream, mode="w") as archive:
            add_tree(archive, prefix, ROOT, rev, "LICENSE", "Makefile", "README.md",
                     "USAGE.md", "bridge", "shared", "examples", "release/vermod.opam",
                     "release/vermod.install", "release/test-opam.sh")
            add_tree(archive, prefix + "/vendor/leanox", leanox, pin, "LICENSE", "NOTICE",
                     "VERSION", "dune-project", "lean-toolchain", "lib", "runtime", "tools")
    data = source.read_bytes()
    url = f"https://github.com/querygraph/vermod/releases/download/v{version}/{source.name}"
    package = destination / "packages" / "vermod" / f"vermod.{version}"
    package.mkdir(parents=True, exist_ok=True)
    (package / "opam").write_text(read("release/vermod.opam") + f'''url {{
  src: "{url}"
  checksum: [
    "sha256={sha256(data).hexdigest()}"
    "sha512={sha512(data).hexdigest()}"
  ]
}}
''')
    print(source)
    print(package / "opam")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--leanox", type=Path, default=ROOT.parent / "leanox")
    args = parser.parse_args()
    stage(args.destination, args.leanox)
