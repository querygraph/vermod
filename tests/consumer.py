"""Exercise build.rs from a separate crate, including a failed imported proof."""
import os
from pathlib import Path
import shutil
from subprocess import run, PIPE
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
CLI = TARGET / "debug/vermod"


def cargo(work, *, error=None):
    # The workspace build has already fetched the pinned dependencies.
    process = run(["cargo", "+stable", "run", "--offline", "--quiet"], cwd=work,
                  env=dict(os.environ, CARGO_TARGET_DIR=str(TARGET / "consumer")),
                  stdout=PIPE, stderr=PIPE, text=True)
    if error is None:
        if process.returncode:
            raise RuntimeError(process.stderr)
    elif process.returncode == 0 or error not in process.stderr or process.stdout:
        raise RuntimeError(f"expected a blocked build: {process}")
    return process.stdout


with TemporaryDirectory() as directory:
    work = Path(directory).resolve()
    run([CLI, "init", "proofs"], cwd=work, check=True)
    (work / "Cargo.toml").write_text(f"""
[package]
name = "vermod-consumer"
edition = "2024"
version = "0.0.0"

[dependencies]
vermod = {{ path = "{ROOT}/vermod" }}

[build-dependencies]
vermod-build = {{ path = "{ROOT}/vermod-build" }}

[profile.dev]
debug = 0
""")
    (work / "build.rs").write_text("""
fn main() {
    vermod_build::generate("proofs", "proofs/module.json", "rule").unwrap();
    vermod_build::generate("proofs", "proofs/extra.json", "extra").unwrap();
}
""")
    (work / "src").mkdir()
    (work / "src/main.rs").write_text("""
mod rule { include!(concat!(env!("OUT_DIR"), "/rule/verified.rs")); }
mod extra { include!(concat!(env!("OUT_DIR"), "/extra/verified.rs")); }

fn main() {
    let n=rule::remaining(9u32.into(), 2u32.into());
    let (delta,_)=extra::arithmetic(n, 3u32.into());
    println!("{delta}");
}
""")
    for name in ("Support.lean", "Extra.lean", "extra.json"):
        shutil.copy(ROOT / "conformance" / name, work / "proofs" / name)
    assert cargo(work) == "4\n"
    dep = work / "proofs/Support.lean"
    valid = dep.read_text()
    dep.write_text(valid.replace("n - d", "n + d", 1))
    cargo(work, error="arithmetic_eq")
    dep.write_text(valid.replace("n - d", "n + d"))
    assert cargo(work) == "10\n"
    print("Consumer rechecked the imported proof, stopped on failure and rebuilt changed code")
