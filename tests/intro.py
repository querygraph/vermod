"""Run the introduction's two clients and the broken-contract experiment."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "examples/recall"
BUILD = ROOT / "_build"
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve() / "debug"
CLI = TARGET / "vermod"
OUTPUT = BUILD / "recall"


def clients(work):
    for name in ("client.ml", "client.rs"):
        shutil.copyfile(SOURCE / name, work / name)
    for name in ("verified.rs", "verified.ml", "verified.mli"):
        shutil.copyfile(OUTPUT / name, work / name)
    subprocess.run(["ocamlfind", "ocamlopt", "-package", "zarith", "-linkpkg",
                    "verified.mli", "verified.ml", "client.ml", "-o", "ocaml"],
                   cwd=work, check=True)
    # Let Cargo locate the runtime and its transitive dependencies.
    shutil.copyfile(ROOT / "Cargo.lock", work / "Cargo.lock")
    (work / "Cargo.toml").write_text(f"""
[workspace]

[package]
name = "recall"
version = "0.0.0"
edition = "2024"

[[bin]]
name = "recall"
path = "client.rs"

[dependencies]
vermod = {{ path = {json.dumps(str(ROOT / 'vermod'))} }}
""")
    for host, command in [
        ("ocaml", [work / "ocaml"]),
        ("rust", ["cargo", "+stable", "run", "--quiet", "--offline",
                  "--target-dir", TARGET.parent / "intro"]),
    ]:
        line = subprocess.check_output(command, cwd=work, text=True).strip()
        print(f"{host}: {line}")
        assert line == "first match = B, joined rank = 3"


def broken_search(work):
    # Keep the reader's files and good output intact.
    shutil.copyfile(SOURCE / "lean-toolchain", work / "lean-toolchain")
    original = (SOURCE / "Recall.lean").read_text()
    broken = original.replace("| .search => .suppress", "| .search => .redact")
    source = work / "Recall.lean"
    source.write_text(broken)
    request = work / "module.json"
    shutil.copyfile(SOURCE / "module.json", request)
    check = [CLI, "check", request, "--root", work]
    result = subprocess.run(check, text=True, capture_output=True)
    assert result.returncode and "hiddenSearch" in result.stderr, result
    print("Vermod rejected the changed decision at hiddenSearch.")

    # A weaker contract can still pass. Removing only the request entry
    # would leave a false declaration in the module.
    source.write_text("".join(line for line in broken.splitlines(keepends=True)
                              if not line.startswith("theorem hiddenSearch ")))
    missing = subprocess.run(check, text=True, capture_output=True)
    assert missing.returncode and "unknown compiled declaration hiddenSearch" in missing.stderr, missing
    spec = json.loads(request.read_text())
    spec["proofs"].remove("hiddenSearch")
    request.write_text(json.dumps(spec))
    report = json.loads(subprocess.check_output(check))
    assert "hiddenSearch" not in report["statements"] and not report["assumptions"]
    print("The same change passed after removing the law and its requirement.")


if __name__ == "__main__":
    subprocess.run([CLI, "build", SOURCE / "module.json", "--root", SOURCE,
                    "--backend", "both", "--out", OUTPUT], check=True)
    report = json.loads((OUTPUT / "report.json").read_text())
    assert report["assumptions"] == []
    with tempfile.TemporaryDirectory(dir=BUILD) as directory:
        clients(Path(directory))
        broken_search(Path(directory))
