"""Ask the existing bootstrap to prove the library and a closed client."""
import hashlib
import io
import os
from pathlib import Path
import re
import subprocess
import tarfile

HERE = Path(__file__).resolve().parent
LIBRARY = ("BUILD.bazel", "src/lib.rt", "specs/Lib.antt", "proofs/Lib.antt", "check/BUILD.bazel")
PHASES = ("rattle", "memory_policy.contracts", "memory_policy.theorem", "memory_policy.typing",
          "check/check_rows.verdict")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def run(files, revision, jobs):
    # Paths in these options are interpreted on the Linux host. With
    # Docker, the host checkout of AnTT may have a different path.
    env = os.environ
    container = env.get("VERMOD_RATTLE_CONTAINER", env.get("ANTT_CONTAINER"))
    cmd = []
    if container:
        cmd = ["docker", "exec", "-i"]
        if env.get("VERMOD_LINUX_USER"):
            cmd += ["-u", env["VERMOD_LINUX_USER"]]
        cmd.append(container)
    default = "/workspace" if container else env.get("RATTLE", str(Path.home() / "src/rattle"))
    cmd += ["bash", "-c", (HERE / "check-rattle.sh").read_text(), "vermod",
            env.get("VERMOD_LINUX_ROOT", default), revision,
            env.get("VERMOD_RATTLE_BIN", ""), env.get("VERMOD_BAZEL", "bazel"),
            str(jobs), env.get("VERMOD_RATTLE_CACHE", "")]
    archive = io.BytesIO()
    with tarfile.open(fileobj=archive, mode="w") as tar:
        for name, data in files.items():
            entry = tarfile.TarInfo(name)
            entry.size = len(data)
            tar.addfile(entry, io.BytesIO(data))
    out = subprocess.check_output(cmd, input=archive.getvalue()).decode()
    pairs = re.findall(r"^([0-9a-f]{64})  (\S+)$", out, re.M)
    result = {name: value for value, name in pairs}
    if (set(result) != set(files) | set(PHASES) or len(pairs) != len(result)
            or any(result[name] != digest(data) for name, data in files.items())):
        raise ValueError("Rattle did not report the exact inputs, compiler and proof artifacts")
    return result
