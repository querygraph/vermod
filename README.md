# Vermod

Vermod builds checked Rust and OxCaml modules. Start with
[one Lean request](shared/vermod/requests/Quota.json) using slean and
LeanOx, or check the TypeSec memory policy through the
[Rattle and Vox pair](antt/README.md) using a shared AnTT specification.

[Read the book on First Pair](https://firstpair.org/books/vermod/) ·
[Online](https://firstpair.org/read/vermod/) ·
[EPUB](https://firstpair.org/vermod/epub/) ·
[PDF](https://firstpair.org/vermod/pdf/)

**New to proofs?** Start with [Verified Modules in Lean, OCaml, and Rust](INTRODUCTION.md).
Follow Dudley through a TypeSec search where even a redacted result can
give away the answer. Run the [example](examples/recall) with `make intro`
after [setup](#build-and-try-it).

[TypeSec 1.0.0 Spinoza](INTRODUCTION.md#typesec-100-spinoza) takes the same
question to a real memory vault. [Set up the release](examples/spinoza/README.md#run-it)
and run `make spinoza` to compare the Lean decisions with the published Rust,
OCaml and Python APIs.

In [The first clerk to finish](INTRODUCTION.md#the-first-clerk-to-finish),
two clerks find visible matches in the wrong order. Link the generated
policy with [Vox](https://github.com/querygraph/vox) parallel arrays.
After installing `aurox`, run `make intro-vox` to test two working callers
and two that lose a result. Then [change a disclosure decision](INTRODUCTION.md#would-we-catch-a-wrong-stamp)
in [Vox 0.3.0](https://github.com/querygraph/vox/releases/tag/v0.3.0).
The same IDs come back, but Vox catches the error in the generated table.

**Two paths for the same 52 decisions.** The
[new chapter](INTRODUCTION.md#one-rule-in-two-programs) follows a
quarantined record through both pairs. After [tool setup](antt/README.md),
`make antt-test` checks the Rattle implementation, the emitted tables
and the parallel OxCaml caller, then rejects three deliberate mistakes.
The AnTT path runs independently of Lean.

| Host | Build path | Client |
| --- | --- | --- |
| Rust | [slean kernel, audit and generator](vermod-build/src) plus [runtime](vermod/src) | [Cargo build script](conformance/build.rs) and [typed calls](conformance/tests/generated.rs) |
| OxCaml | [LeanOx bridge](bridge/export.ml) or [upstream Dune adapter](https://github.com/querygraph/leanox/blob/58f7c4283a417af584f0726be14c4af596cbbfee/tools/vermod_leanox.py) | [OCaml client](https://github.com/querygraph/leanox/blob/58f7c4283a417af584f0726be14c4af596cbbfee/examples/verified_access/client.ml) |
| Rust with Rattle | [Total functions](antt/memory/src/lib.rt) and a [closed client](antt/tables.py) | [Generated Rust table and observer](antt/memory/observe.rs) |
| OxCaml with Vox | [The same specification](antt/memory/specs/Lib.antt) and [the law](antt/memory/Law.antt) | [The typed search client](https://github.com/querygraph/vox/blob/314423098863f3be9ec26b4fd056c1e8dbf43558/examples/typesec/recall.ml) |

Vermod’s Lean backend implements the **one elaboration, two kernels** path in the
[shared design](shared/vermod/DESIGN.md). LeanOx elaborates the source and
checks its environment. Rust independently replays the complete export
with the kernel from [slean](https://github.com/vjeux/slean), a Lean
implementation in Rust by [@vjeux](https://github.com/vjeux). Vermod audits
the checked declarations and lowers executable terms. Both outputs use the
same Lean files. No Lean or OxCaml process runs inside the deployed Rust
application.

## Install a release

In an [OxCaml switch](https://oxcaml.org/get-oxcaml/) with Python 3.10+
and OCaml 5.4, install the bridge and try the bundled example.

```sh
opam repository add vermod 'git+https://github.com/querygraph/vermod.git#opam' --rank=-1
opam install vermod.0.1.0
eval "$(opam env)"
share=$(opam var vermod:share)
vermod-ocaml "$share/Quota.json" --root "$share" --out _build/quota
```

Install the Rust CLI from [crates.io](https://crates.io/crates/vermod-build)
with stable Rust. The [runtime](https://crates.io/crates/vermod) goes in
your application’s dependencies.

```sh
cargo +stable install --locked --version 0.1.0 vermod-build
vermod init proofs
vermod check proofs/module.json --root proofs
```

See [Cargo integration](USAGE.md#cargo) and [release packaging](release/README.md).

## Build and try it

Use a Unix host, stable Rust via rustup, Python 3.10+, and an OxCaml
opam switch with Dune 3.20+, ocamlfind, zarith and yojson. The default
switch is `5.4.0+ox`. The full tests also need Lean 4.36.0 through elan,
including leanexport. The [Makefile](Makefile) pins LeanOx and
[Cargo.lock](Cargo.lock) pins slean.

```sh
make bootstrap LEANOX=.deps/leanox
export VERMOD_BRIDGE="$PWD/_build/vermod-export"
export PATH="$PWD/target/debug:$PATH"

vermod build shared/vermod/requests/Quota.json --root shared --backend both --out _build/quota
cat _build/quota/verified.mli
vermod init _build/starter
vermod check _build/starter/module.json --root _build/starter
make test LEANOX=.deps/leanox
```

With a sibling LeanOx checkout at the pinned revision, use `make` and
`make test` directly. Use `SWITCH=...` or `LEANOX=/path/to/leanox` to
select other locations. The Rust builder needs the bridge when processing
Lean sources. Existing consumers can pin Vermod as a Git dependency or
use local paths. See [using Vermod in a project](USAGE.md).

The CLI accepts `--backend rust` (default), `oxcaml` or `both`. It
publishes `verified.rs`, `verified.ml` and `verified.mli` as appropriate,
together with `report.json`. The output path is a symlink to a version
directory. A failed check leaves the previous link intact and returns a
failure. The host build must propagate that failure.

## What is checked

- [Shared inputs](shared/vermod/README.md) include the Lean sources,
  requests, rejection cases and [expected observations](shared/examples/verified_access/parity.jsonl).
  The portable format stays independent of the host compilers.
- [Contract audit](vermod-build/src/audit.rs) follows theorem statements
  through definitions for coverage. A separate walk follows complete proof
  bodies, types and recursor rules for assumptions. Only a syntactic universal
  Nat bound can select a checked machine-integer interface.
- [Schemas](vermod-build/src/schema.rs) describe signatures, records,
  variants, recursive families, erased type arguments and callbacks.
  [Rust lowering](vermod-build/src/lower.rs) emits a private static program
  evaluated lazily by the Rust runtime. This is an interpreter for erased
  terms. The Rust wrappers and codecs are generated from the schema.
- [Conformance](tests/conformance.py) runs both compiled adapters against
  withheld results, checks byte stability with one and eight workers,
  and tests invalid contracts and preservation of prior output.
  [Consumer tests](tests/consumer.py) change an imported Lean definition
  and check that Cargo blocks a stale proof and rebuilds after repair.

Proofs establish their statements in the checked environment with the
reported assumptions. Review the laws for adequacy. Code generation,
runtime primitives, codecs, client logic and scheduling remain trusted.
Differential tests provide evidence on the observed cases. They cannot
prove an arbitrary Rust or OCaml application correct.

The shared material is adapted from [LeanOx](https://github.com/querygraph/leanox/tree/6ba0e3be0f1373e18137ccd2a3b2dbb8f16963ba)
under the [Apache License 2.0](LICENSE).
