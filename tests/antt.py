"""Check real negative examples, finite table validation and atomic publication."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "antt"))
from pair import publish, read_request
from rattle import digest
from tables import render, rattle_checks


def expect_failure(call):
    try:
        call()
    except ValueError:
        return
    raise AssertionError("accepted an invalid input")


def check(result, client, jobs):
    target = result.readlink()
    raw = (result / "report.json").read_bytes()
    report = json.loads(raw)
    request, _ = read_request()
    if (request != report["request"] or report["rows"] != 52
            or report["vox"]["sources"]["recall.ml"] != digest(client.read_bytes())):
        raise ValueError("unexpected result")
    artifacts = {name: (result / name).read_bytes() for name in report["artifacts"]}
    if report["artifacts"] != {k: digest(v) for k, v in artifacts.items()}:
        raise ValueError("modified output")
    rows = artifacts["observations.txt"].decode().splitlines()
    if artifacts["check_rows.rt"] != rattle_checks(rows):
        raise ValueError("the test did not use the published table")
    for index, invalid in ((0, "true -1"), (15, "yes 3"), (17, "Reveal"), (48, "Visible")):
        changed = rows.copy()
        changed[index] = invalid
        expect_failure(lambda: render(changed))
    expect_failure(lambda: render(rows[:-1]))
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "out"
        publish(path, report, artifacts)
        publish(path, report, artifacts)
        (path / "verified.ml").write_text("stale")
        expect_failure(lambda: publish(path, report, artifacts))
        other = Path(tmp) / "other"
        other.symlink_to("unrelated")
        expect_failure(lambda: publish(other, report, artifacts))
    for case, errors in (
        ("rattle", ["Checking the theorem of //vermod/memory:memory_policy failed",
                    "error: `verdict` has goals"]),
        ("table", ["Checking the theorem of //vermod/memory/check:check_rows failed",
                   "error: `main` has goals"]),
        ("projection", ['"code": "V104"', '"actual": "Redact"', '"expected": "Suppress"']),
    ):
        cmd = [sys.executable, "-B", Path(__file__).with_name("antt_fault.py"),
               case, result, client, "-j", jobs]
        p = subprocess.run(cmd, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        if p.returncode != 1 or not all(message in p.stdout for message in errors):
            raise ValueError(f"unexpected outcome of {case}: {p.stdout[:2000]}")
        if result.readlink() != target or raw != (result / "report.json").read_bytes():
            raise ValueError("a failed check changed the last good result")
        print("Rejected", case, flush=True)


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3])
