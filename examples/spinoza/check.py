"""Cross-check the released APIs with both generated libraries and expected replies."""
import itertools
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "_build/spinoza"
NATIVE = {"Rust": OUT / "cargo/debug/vermod-spinoza", "OCaml": OUT / "ocaml"}


def require(actual, expected, context):
    if actual != expected:
        raise SystemExit(f"{context}: expected {expected!r}, got {actual!r}")


def laws():
    for module in ["Labels", "Visibility"]:
        report = json.loads((OUT / module / "report.json").read_text())
        require(report["assumptions"], [], module)
        request = json.loads((HERE / f"proofs/{module}.json").read_text())
        require(request["policy"], {"noAxioms": True, "allow": []}, module)
        require(report["request"], request, module)

    pairs = list(itertools.product(range(4), repeat=2))
    expected = [f"{str(a <= b).lower()} {max(a, b)}" for a, b in pairs]
    # Each position names the first check that fails. An expired record fails
    # when its flag is true. The other four checks fail when false.
    reasons = ["Outside", "Quarantined", "Invalid", "Expired", "Denied"]
    for bits in itertools.product([False, True], repeat=5):
        inside, unrestricted, valid, expired, allowed = bits
        checks = [inside, unrestricted, valid, not expired, allowed]
        expected.append(next((reason for passed, reason in zip(checks, reasons)
                              if not passed), "Visible"))
    modes = list(itertools.product([False, True], repeat=2))
    expected.extend(["Suppress", "Redact", "Reveal", "Reveal"])
    outputs = {}
    for name, exe in NATIVE.items():
        rows = subprocess.check_output([exe, "--laws"], cwd=HERE, text=True).splitlines()
        require(len(rows), len(expected), name)
        for i, (got, want) in enumerate(zip(rows, expected)):
            require(got, want, f"{name} decision {i}")
        outputs[name] = rows
    print("Lean -> Rust and OCaml: 16 label pairs, 32 eligibility cases, 4 disclosures")
    for name, exe in NATIVE.items():
        first = subprocess.check_output([exe, "--limit"], cwd=HERE, text=True)
        require(first, "B: pistachio\n", name + " one-slot recall")
    print("Typed vaults: [A, B] at Internal -> [B] at Public with limit 1")
    # Both backends matched the independent table. Use their outputs for
    # the next test, with Public = 0 and Internal = 1.
    rows = outputs["Rust"]
    within = {pair: row.startswith("true ") for pair, row in zip(pairs, rows)}
    disclose = dict(zip(modes, rows[-len(modes):], strict=True))
    # Conversation notes are Internal (rank 1).
    return {(ceiling, report): disclose[within[1, rank], report]
            for rank, ceiling in enumerate(["public", "internal"])
            for report in (False, True)}


def memory(disclosures):
    alice = "memory/user:alice/profile"
    text = "Alice prefers espresso"
    note = dict(space=alice, text=text, kind="profile")
    # Only the inputs go to clients. The last column stays in this runner.
    suppress = disclosures["public", False]
    redact = disclosures["public", True]
    reveal = disclosures["internal", False]
    scan = disclosures["internal", True]
    cases = [
        ("Reader write", "reader", "remember", note, "Deny"),
        ("Keeper write", "keeper", "remember", note, "Save"),
        ("Reader in Bob's space", "reader", "recall", dict(space="memory/user:bob/profile"), "Deny"),
        ("Internal scan", "reader", "recall", dict(space=alice, clearance="internal"), scan),
        ("Public scan", "reader", "recall", dict(space=alice, clearance="public"), redact),
        ("Internal search", "reader", "recall", dict(space=alice, clearance="internal", query="espresso"), reveal),
        ("Public search", "reader", "recall", dict(space=alice, clearance="public", query="espresso"), suppress),
        ("Public miss", "reader", "recall", dict(space=alice, clearance="public", query="latte"), "Miss"),
    ]
    data = "".join(json.dumps(dict(subject="agent:" + role, tool="memory." + tool, args=args)) + "\n"
                   for _, role, tool, args, _ in cases)
    clients = {name: [exe] for name, exe in NATIVE.items()}
    clients["Python"] = [sys.executable, "-I", HERE / "client.py"]
    for name, command in clients.items():
        replies = subprocess.check_output(command, input=data, text=True, cwd=HERE).splitlines()
        require(len(replies), len(cases), name)
        # IDs are random. Require every visible ID to match this vault's write.
        saved = json.loads(replies[1])["id"]
        if not isinstance(saved, str) or not saved:
            raise SystemExit(f"{name}: missing record ID")
        stub = dict(id=saved, label="internal")
        expected = {
            "Deny": {"denied": True},
            "Save": {"id": saved},
            "Reveal": {"hits": [dict(stub, text=text, kind="profile")], "redacted": []},
            "Redact": {"hits": [], "redacted": [stub]},
            "Suppress": {"hits": [], "redacted": []},
            "Miss": {"hits": [], "redacted": []},
        }
        for (title, _, _, _, decision), reply in zip(cases, replies):
            require(json.loads(reply), expected[decision], f"{name} / {title}")
    print("TypeSec 1.0.0 Spinoza: Rust, OCaml and Python agree")
    for title, _, _, _, decision in cases:
        print(f"  {title:<24} {decision}")


if __name__ == "__main__":
    # Exercise the native library shipped with the Python distribution.
    os.environ.pop("TYPESEC_NATIVE_LIB", None)
    memory(laws())
