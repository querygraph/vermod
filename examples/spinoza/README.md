# TypeSec 1.0.0 Spinoza in Vermod

Can a reader discover that a private note mentions espresso? In the
[TypeSec book's memory chapter](https://firstpair.org/read/typesec/chapters/chapter-010.html#the-guarded-agent-surface),
agents use a policy to access a memory vault. The [Vermod walkthrough](../../INTRODUCTION.md#typesec-100-spinoza)
follows a read from Lean decisions through two typed vaults and three clients.

## Run it

Start with [Vermod's build tools](../../README.md#build-and-try-it), including
Lean 4.36.0 via elan, stable Rust via rustup, Python 3.10+ with venv and pip,
and the OxCaml switch. Use Dune 3.22+ and install the libcurl development
files. Run these commands from the Vermod root. Skip the repository command
if the switch already uses TypeSec's opam repository.

```sh
opam repository add --switch=5.4.0+ox typesec 'git+https://github.com/querygraph/typesec.git#opam' --rank=-1
opam install --switch=5.4.0+ox typesec.1.0.0
make bootstrap LEANOX=.deps/leanox
make spinoza LEANOX=.deps/leanox
```

With a pinned sibling LeanOx checkout, replace both make commands with
`make spinoza`. For another OxCaml switch, change the opam commands and
pass `SWITCH=your-switch` to make.

The example runs separately from `make test`. It needs no TypeSec checkout,
server, model or credentials. The [Rust client](src/main.rs) uses
[crates.io packages](Cargo.toml) with a separate lockfile. The
[OCaml client](client.ml) links the installed `typesec.memory` library.
The [Python client](client.py) imports [MemoryGate](https://github.com/querygraph/typesec/blob/v1.0.0/crates/typesec-python/python/typesec/_native.py)
from the [SHA-256 pinned source distribution](requirements.txt). The first
run builds it in `_build/spinoza/venv` using the OxCaml switch.

## What to look for

| Check | Expected observation |
| --- | --- |
| [Labels](proofs/Labels.lean) | Both generated libraries and both installed label APIs agree on comparison and join for all 16 ordered pairs. |
| [Visibility](proofs/Visibility.lean) | Generated Rust and OCaml agree with the first failing check in 32 cases and the disclosure decision in four cases. |
| One result | Both typed vaults return A then B at Internal. At Public, with a limit of one, they skip A and return B. |
| Eight tool requests | All three clients deny the reader's write and access to Bob's space. The keeper saves Alice's note. Five reads check the hits and redactions, including a hidden match and a genuine miss. |

Each client starts with the same [policy](policy.yaml) and an empty vault.
The [runner](check.py) uses each vault's new record ID when checking its
replies. Python calls the native OCaml implementation. It tests the binding
and JSON conversion. Spinoza's `MemoryGate.recall` has no limit parameter,
so the one-result check uses the typed APIs directly.

To rerun the comparisons or inspect the one-result case after building, use

```sh
cd examples/spinoza
../../_build/spinoza/venv/bin/python -I check.py
../../_build/spinoza/cargo/debug/vermod-spinoza --limit
../../_build/spinoza/ocaml --limit
```

Use `--laws` in place of `--limit` to print all 52 observations. The
corresponding build reports are in `_build/spinoza/{Labels,Visibility}/report.json`
under the repository root. The proofs cover pure decisions. These tests also
exercise host behavior such as result ordering and request decoding.

## Sources

The [Spinoza book](https://github.com/querygraph/typesec/releases/download/v1.0.0/typesec.1.0.0.pdf)
and [release](https://github.com/querygraph/typesec/releases/tag/v1.0.0)
supply the examples. The Lean sources, JSON requests and Lean toolchain in
[proofs](proofs) are unchanged from [TypeSec v1.0.0](https://github.com/querygraph/typesec/tree/v1.0.0/proofs/vermod).
The observation loops and policy adapt that directory's observers and
the [Rust](https://github.com/querygraph/typesec/blob/v1.0.0/examples/memory_agent.rs)
and [OCaml](https://github.com/querygraph/typesec/tree/v1.0.0/oxcaml/examples/memory_agent)
memory agent examples. This material is used under the
[Apache License 2.0](../../LICENSE).
