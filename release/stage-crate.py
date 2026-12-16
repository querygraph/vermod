"""Build a self-contained vermod-build source tree for the crates.io registry."""
import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "vermod-build"
SLEAN = ("slean-kernel", "slean-config", "slean-ndjson", "slean-term", "slean-hash")


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], text=True)


def checkout():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version=1"], cwd=ROOT))
    kernel, = [p for p in metadata["packages"] if p["name"] == "slean-kernel"]
    return Path(kernel["manifest_path"]).parents[2]


def adapt(source, module=None):
    # Keep the vendored modules private. Absolute references that used to
    # start at another crate root must now start at the corresponding module.
    if module:
        source = source.replace("crate::", f"crate::{module}::")
    source = re.sub(r"(?<!::)\bslean_(kernel|config|hash|term|ndjson)::", r"crate::slean_\1::", source)
    source = source.replace("crate::slean_config::logln!", "crate::logln!")
    # rustdoc runs examples as external users. Convert the term-store
    # example to a unit test so it can exercise the same private API.
    if module == "slean_term" and "//! use crate::slean_term::*;" in source:
        fence = "```"
        start = source.index(f"//! {fence}\n//! use crate::slean_term::*;")
        end = source.index(f"//! {fence}", start + 5) + 4 + len(fence)
        example = source[start:end].splitlines()[1:-1]
        source = source[:start] + source[end:]
        source += "\n#[test]\nfn term_store_example() {\n"
        source += "".join("    " + line.removeprefix("//! ") + "\n" for line in example)
        source += "}\n"
    if module:
        source = "// Adapted by Vermod for private module paths. See NOTICE.\n" + source
    return source


def stage(out):
    manifest = (BUILD / "Cargo.toml").read_text()
    deps = tomllib.loads(manifest)["dependencies"]
    pin, = {dep["rev"] for name, dep in deps.items() if name.startswith("slean-")}
    if f'const SLEAN: &str = "{pin}"' not in (BUILD / "src/lib.rs").read_text():
        raise SystemExit("slean pins differ")
    upstream = checkout()
    if git(upstream, "rev-parse", "HEAD").strip() != pin:
        raise SystemExit("Cargo checkout disagrees with slean pin")
    out.mkdir(parents=True, exist_ok=False)
    src = out / "src"
    src.mkdir()
    shutil.copyfile(ROOT / "LICENSE", out / "LICENSE")
    shutil.copyfile(BUILD / "README.md", out / "README.md")
    (out / "NOTICE").write_text(
        f"Vermod bundles five modules from https://github.com/vjeux/slean/tree/{pin}\n"
        "The release script adapts crate and macro paths for private modules.\n"
        "The upstream notice follows. The libuv, Cranelift, CaDiCaL and Zstandard\n"
        "components described there are not bundled in this crate.\n\n" +
        git(upstream, "show", f"{pin}:NOTICE"))
    template = out / "template"
    template.mkdir()
    for file in [ROOT / "shared/lean-toolchain", ROOT / "examples/Rule.lean", ROOT / "examples/module.json"]:
        shutil.copyfile(file, template / file.name)

    modules = []
    for name in SLEAN:
        module = name.replace("-", "_")
        prefix = f"crates/{name}/src/"
        files = git(upstream, "ls-tree", "-r", "--name-only", pin, prefix).splitlines()
        for file in files:
            path = src / module / file.removeprefix(prefix)
            if path.name == "lib.rs":
                path = path.with_name("mod.rs")
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_text(adapt(git(upstream, "show", f"{pin}:{file}"), module))
        # Upstream owns the kernel and reader unsafe code. Keep the ban on
        # unsafe Rust in Vermod's own modules.
        modules.append(f"#[allow(unsafe_code, dead_code, unused_imports)]\nmod {module};")
    for file in (BUILD / "src").glob("*.rs"):
        code = adapt(file.read_text())
        if file.name == "lib.rs":
            code = code.replace("#![forbid(unsafe_code)]", "#![deny(unsafe_code)]\n" + "\n".join(modules))
        if file.name == "main.rs":
            code = code.replace("../../shared/", "../template/").replace("../../examples/", "../template/")
        (src / file.name).write_text(code)

    # Cargo excludes nested packages. These are private Rust modules with
    # the same registry dependencies as the five pinned upstream crates.
    manifest = re.sub(r"^slean-[^\n]+\n", "", manifest, flags=re.MULTILINE)
    manifest += """
[workspace]

[features]
nbe-stats = []

[dependencies.blake3]
version = "1"

[dependencies.hashbrown]
version = "0.17"

[dependencies.memchr]
version = "2"

[dependencies.num-bigint]
version = "0.5"

[dependencies.num-integer]
version = "0.1"

[dependencies.num-traits]
version = "0.2"

[dependencies.rustc-hash]
version = "2"

[dependencies.smallvec]
version = "1"

[target.'cfg(target_os = "linux")'.dependencies]
libc = "0.2"

[target.'cfg(windows)'.dependencies]
getrandom = "0.4"
"""
    (out / "Cargo.toml").write_text(manifest)
    shutil.copyfile(ROOT / "Cargo.lock", out / "Cargo.lock")
    subprocess.run(["cargo", "metadata", "--offline", "--format-version=1"],
                   cwd=out, stdout=subprocess.DEVNULL, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path, help="new directory outside the checkout")
    stage(parser.parse_args().destination.resolve())
