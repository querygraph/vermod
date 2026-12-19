"""Run real failing proof obligations only in private copies of inputs."""
import argparse
import subprocess
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "antt"))
from pair import read_request, prove_vox
from rattle import LIBRARY, run


def replace(data, before, after):
    if data.count(before) != 1:
        raise ValueError(f"negative example needs review: {before!r}")
    return data.replace(before, after)


def change(which, result, client, jobs):
    request, files = read_request()
    if which == "projection":
        inputs = {"verified.ml": (result / "verified.ml").read_bytes(),
                  "Spec.antt": files["specs/Lib.antt"], "Law.antt": files["Law.antt"],
                  "recall.ml": replace(client.read_bytes(), b"disclosure within false", b"disclosure within true")}
        with tempfile.TemporaryDirectory() as tmp:
            prove_vox(Path(tmp), inputs, request, jobs, "vox")
        return
    rattle = {k: files[k] for k in LIBRARY}
    rattle["check/proofs/Lib.antt"] = files["proofs/Lib.antt"]
    rattle["check/src/main.rt"] = (result / "check_rows.rt").read_bytes()
    if which == "rattle":
        rattle["src/lib.rt"] = replace(rattle["src/lib.rt"], b"return Verdict::Quarantined;",
                                       b"return Verdict::Visible;")
    else:
        rattle["check/src/main.rt"] = replace(rattle["check/src/main.rt"],
            b"match disclosure(false, false) {\n        Disclosure::Suppress",
            b"match disclosure(false, false) {\n        Disclosure::Redact")
    run(rattle, request["rattle"], jobs)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("which", choices=["projection", "rattle", "table"])
    p.add_argument("result", type=Path)
    p.add_argument("client", type=Path)
    p.add_argument("-j", type=int, default=4)
    args = p.parse_args()
    try:
        change(args.which, args.result, args.client, args.j)
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
    except ValueError as error:
        sys.exit(str(error))
