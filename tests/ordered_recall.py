"""Compile the Vox chapter and demonstrate the caller's ordering error."""
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "_build/recall"


def compile_and_run(work, caller):
    (work / "ordered_recall.ml").write_text(caller)
    subprocess.run(["ocamlfind", "ocamlopt", "-package", "zarith,aurox", "-linkpkg",
                    "verified.mli", "verified.ml", "ordered_recall.ml", "-o", "demo"],
                   check=True, cwd=work)
    return subprocess.run([work / "demo"], cwd=work, text=True, capture_output=True)


def main():
    source = (ROOT / "examples/recall/ordered_recall.ml").read_text()
    original = "Iarray.find_map Fun.id answers"
    if source.count(original) != 1:
        raise SystemExit("Review the caller edit in the Vox chapter")
    with tempfile.TemporaryDirectory(dir=BUILD) as directory:
        work = Path(directory)
        for file in ("verified.mli", "verified.ml"):
            shutil.copyfile(BUILD / file, work / file)
        good = compile_and_run(work, source)
        good.check_returncode()
        if good.stdout.splitlines() != ["first match = B, without A = B, 2295 pooled checks",
                                       "18432 visible prefixes"]:
            raise SystemExit(f"Unexpected ordered result {good.stdout!r}")
        bad = compile_and_run(work, source.replace(original, "Iarray.get answers 0"))
        if not bad.returncode or "the hidden row consumed a slot" not in bad.stderr:
            raise SystemExit(f"Expected an ordering failure, got {bad}")
        print("Taking the first envelope before suppression loses B.")
        limited = "~limit decide rows"
        if source.count(limited) != 1:
            raise SystemExit("Review the early cutoff in the Vox chapter")
        truncated = "Iarray.sub rows ~pos:0 ~len:(min limit (Iarray.length rows))"
        early = source.replace(limited, f"~limit decide ({truncated})")
        bad = compile_and_run(work, early)
        if not bad.returncode or "the hidden row changed a result" not in bad.stderr:
            raise SystemExit(f"Expected a cutoff failure, got {bad}")
        print("Giving Aurox a truncated list of matches also loses B.")
        print(good.stdout, end="")


if __name__ == "__main__":
    main()
