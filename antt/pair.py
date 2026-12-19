"""Build the memory policy through Rattle and Vox, without a Lean dependency."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from rattle import digest, HERE, LIBRARY, run as prove_rattle
from tables import observe, rattle_checks

MEMORY = HERE / "memory"
REQUEST = MEMORY / "request.json"
INPUTS = (*LIBRARY, "Law.antt", "observe.rs", "observe.ml")
REV = "3237c1496bb7566637d2bacf51c67d8c984d4e56"


def read_request():
    request = json.loads(REQUEST.read_bytes())
    files = {name: (MEMORY / name).read_bytes() for name in INPUTS}
    if (request["schema"] != "vermod.memory.1" or request["pair"] != ["rattle", "vox"]
            or request["rattle"] != REV or request["vox"] != "0.3.0"
            or request["policy"] != {"noAxioms": True, "allow": []}
            or request["inputs"] != {k: digest(v) for k, v in files.items()}
            or set(request["statements"]) != {"law"}):
        raise ValueError("unreviewed memory policy or prover settings")
    return request, files


def prove_vox(project, inputs, request, jobs, tool):
    out = project / "checked"
    for name, data in inputs.items():
        (project / name).write_bytes(data)
    # Running outside a checkout also exercises a standalone installation.
    p = subprocess.run([tool, "prove", project, "--recall", "--out", out,
                        "-j", str(jobs), "--json"], cwd=project, stdout=subprocess.PIPE)
    if p.returncode:
        raise ValueError(f"Vox rejected the client: {p.stdout.decode(errors='replace')[-1900:]}")
    result = json.loads(p.stdout)
    claims = set(result["claims"])
    if (result != json.loads((out / "result.json").read_bytes())
            or result["format"] != "vox-law-1" or result["project"] != "recall"
            or result["rattle"] != REV or result["kernels"] != ["new", "proved"]
            or result["axioms"] != [] or len(claims) != 82
            or not {"source_hidden", "source_order", "source_decision", "law"} <= claims
            or set(result["statements"]) != claims
            or result["statements"]["law"] != request["statements"]["law"]
            or result["model"] != digest((out / "Lib.antt").read_bytes())
            or result["sources"] != {k: digest(v) for k, v in inputs.items()}):
        raise ValueError("changed Vox inputs, trust policy or statements")
    return result


def compare(args, files):
    for path, name in ((args.rust, "verified.rs"), (args.oxcaml, "verified.ml")):
        if path is not None and path.read_bytes() != files[name].encode():
            raise ValueError(f"{path} differs from the generated {name}")


def build(args, work):
    if args.jobs < 1:
        raise ValueError("expected a positive job count")
    request, source = read_request()
    client = args.client.read_bytes()
    path = shutil.which("vox")
    tool = Path(path).resolve() if path else None
    if not tool or subprocess.check_output([tool, "--version"], cwd=work, text=True).strip() != "vox " + request["vox"]:
        raise ValueError("put Vox " + request["vox"] + " on PATH")
    (work / "observe.ml").write_bytes(source["observe.ml"])
    files, rows = observe(work, source["src/lib.rt"].decode(), source["observe.rs"])
    compare(args, files)
    # The observer proposes a finite table. The proved Rattle client and
    # the typed Vox client both check that same proposal.
    checks = rattle_checks(rows)
    proof = prove_rattle({**{k: source[k] for k in LIBRARY},
                          "check/src/main.rt": checks,
                          "check/proofs/Lib.antt": source["proofs/Lib.antt"]}, REV, args.jobs)
    project = work / "project"
    project.mkdir()
    ox = prove_vox(project, {"verified.ml": files["verified.ml"].encode(), "recall.ml": client,
                             "Spec.antt": source["specs/Lib.antt"], "Law.antt": source["Law.antt"]},
                   request, args.jobs, tool)
    if (request, source) != read_request() or args.client.read_bytes() != client:
        raise ValueError("inputs changed while checking memory policy")
    compare(args, files)
    artifacts = {k: v.encode() for k, v in files.items()}
    artifacts["observations.txt"] = ("\n".join(rows) + "\n").encode()
    artifacts["check_rows.rt"] = checks
    artifacts["Lib.antt"] = (project / "checked/Lib.antt").read_bytes()
    report = dict(schema="vermod.memory.report.1", request=request, rattle=proof,
                  vox={k: v for k, v in ox.items() if k != "directory"},
                  rows=len(rows), artifacts={k: digest(v) for k, v in artifacts.items()})
    return report, artifacts


def publish(path, report, files):
    # An unsuccessful build or publication must preserve the previous link.
    path = path.absolute()
    path.parent.mkdir(parents=True, exist_ok=True)
    prefix = "." + path.name + "-"
    with tempfile.TemporaryDirectory(prefix=".vermod-", dir=path.parent) as folder:
        if path.is_symlink():
            target = os.readlink(path)
            if not target.startswith(prefix) or "/" in target or len(target) != len(prefix) + 64:
                raise ValueError(f"refusing to replace an unrelated link at {path}")
        elif path.exists():
            raise ValueError(f"expected an unused path or a link at {path}")
        data = (json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode()
        dest = path.with_name(prefix + digest(data))
        stage = Path(folder) / "version"
        stage.mkdir()
        for name, content in {**files, "report.json": data}.items():
            (stage / name).write_bytes(content)
        if not dest.exists():
            stage.rename(dest)
        elif (dest.is_symlink() or {f.name for f in dest.iterdir()} != {f.name for f in stage.iterdir()}
              or any((dest / f.name).is_symlink() or (dest / f.name).read_bytes() != f.read_bytes()
                     for f in stage.iterdir())):
            raise ValueError(f"modified previous result {dest}")
        link = Path(folder) / "current"
        link.symlink_to(dest.name)
        os.replace(link, path)


def main():
    parser = argparse.ArgumentParser(prog="vermod antt", description=__doc__)
    parser.add_argument("command", choices=["check", "build"])
    parser.add_argument("--client", type=Path, required=True, help="the actual recall.ml caller")
    parser.add_argument("--rust", type=Path, help="require identical checked-in Rust code")
    parser.add_argument("--oxcaml", type=Path, help="require identical checked-in OxCaml code")
    parser.add_argument("--out", type=Path, help="build publishes an atomic link here")
    parser.add_argument("-j", "--jobs", type=int, default=4)
    args = parser.parse_args()
    if (args.command == "build") != bool(args.out):
        parser.error("build requires --out, check has no output directory")
    try:
        with tempfile.TemporaryDirectory(prefix="vermod-antt-") as folder:
            report, artifacts = build(args, Path(folder).resolve())
        if args.out:
            publish(args.out, report, artifacts)
        else:
            print(json.dumps(report, ensure_ascii=False, sort_keys=True))
    except (KeyError, ValueError, OSError, subprocess.CalledProcessError) as problem:
        # A compiler command can contain an entire script. Leave its own
        # diagnostic on stderr and keep the wrapper message short.
        message = (f"compiler exited with status {problem.returncode}"
                   if isinstance(problem, subprocess.CalledProcessError) else str(problem))
        parser.exit(1, "vermod antt: " + message + "\n")
