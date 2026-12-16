"""Drive Spinoza's published MemoryGate with the same requests as both routers."""
from importlib.metadata import version
import json
import sys

from typesec import MemoryGate


def execute(gate, subject, tool, args):
    try:
        if tool == "memory.remember":
            return {"id": gate.remember(subject, **args)}
        if tool == "memory.recall":
            return json.loads(gate.recall(subject, **args))
        raise ValueError(tool)
    except PermissionError:
        return {"denied": True}


if __name__ == "__main__":
    if version("typesec") != "1.0.0":
        raise SystemExit("Install TypeSec 1.0.0 Spinoza from requirements.txt")
    vault = MemoryGate.from_file("policy.yaml")
    for line in sys.stdin:
        print(json.dumps(execute(vault, **json.loads(line))))
