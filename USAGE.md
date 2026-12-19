# Using Vermod in a project

For the TypeSec policy, [the AnTT driver](antt/README.md) checks
the Rattle implementation and a typed Vox client without Lean.
It accepts the memory interface only. The rest of this guide
describes the general Lean request format.

## Choose a boundary

Start with a pure decision, data transformation or state transition.
Keep parsing, persistence, effects and concurrency in the host. Describe
denials, failures, payloads, numeric limits and precedence explicitly.
Require enough laws to distinguish correct answers from degenerate ones.
For example, [Quota](shared/examples/verified_access/Quota.lean) needs both
sides of the clamp in addition to its bound.

1. Run `vermod init proofs` in the consuming crate, or use an existing
   source bundle with a `lean-toolchain` pin. Edit the [starter](examples)
   to describe your component. All transitive local imports belong under
   the same root. Do not duplicate the Lean files per backend.
2. List fully qualified exports, proofs, bounds and assumptions in the
   [v1 request](shared/vermod/requests). Use `noAxioms: true` and an empty
   allow list whenever possible. In closure mode only the listed assumptions
   may be reachable. A permitted assumption still cannot supply executable code.
3. Run `vermod check proofs/module.json --root proofs`. Inspect the schema,
   statements, zero-based bound positions and actual assumptions.
   Use `--prelude FILE.ndjson` for a separately pinned prelude. The scheduler
   example uses `make _build/scheduler.ndjson` and
   `--prelude _build/scheduler.ndjson`. The prelude is a build input outside
   the v1 request.
4. Wire the generated module into the host at the point the decision is
   made. Add a host test for every export. When replacing an existing
   implementation, run the old and new calls on the same inputs, including
   rejected inputs and boundary values, before removing the old path.

## Cargo

[Install the bridge](README.md#install-a-release) and keep `vermod-export`
on PATH, or [build it locally](README.md#build-and-try-it) and set
`VERMOD_BRIDGE=/absolute/path/to/vermod/_build/vermod-export`.

Use the [runtime](https://crates.io/crates/vermod) and
[builder](https://crates.io/crates/vermod-build) from crates.io in the
consuming crate’s `Cargo.toml`.

```toml
[dependencies]
vermod = "=0.1.0"

[build-dependencies]
vermod-build = "=0.1.0"
```

If you started with the [project registry](https://github.com/querygraph/vermod/tree/cargo),
remove `registry = "vermod"` from both dependencies and run `cargo build`
to refresh the lockfile. The v0.1.0 archives on both registries are identical.

For Git dependencies, use
`{ git = "https://github.com/querygraph/vermod.git", tag = "v0.1.0" }`
for both. For local development use `{ path = "../vermod/vermod" }` and
`{ path = "../vermod/vermod-build" }` respectively. Commit the consumer's
Cargo.lock. The generator uses slean only at build time.

In `build.rs`, fail the build if any stage fails.

```rust
fn main() {
    vermod_build::generate("proofs", "proofs/module.json", "rule")
        .expect("verify Rule and generate its Rust library");
}
```

In the consuming module, include the generated file and call its typed API.

```rust
pub mod rule {
    include!(concat!(env!("OUT_DIR"), "/rule/verified.rs"));
}

fn main() {
    let left = rule::remaining(9u32.into(), 2u32.into());
    assert_eq!(left, 7u32.into());
}
```

The builder tracks the request, toolchain, bridge, source files, imports
and prelude. Changing the generator or runtime rebuilds the corresponding
Cargo dependency. See [a multi-module build](conformance/build.rs) for
custom `vermod_build::Build` options and the scheduler prelude.

## OxCaml

The opam command `vermod-ocaml proofs/module.json --root proofs --out _build/rule`
runs LeanOx on its own and emits the interface and implementation. The
Rust CLI also replays the export with slean and writes a report. Use the
two generated files together.

```sh
vermod build proofs/module.json --root proofs --backend oxcaml --out _build/rule
mkdir -p _build/client
cp _build/rule/verified.{ml,mli} _build/client/
cd _build/client
echo 'let () = assert (Z.equal (Verified.lean_remaining (Z.of_int 9) (Z.of_int 2)) (Z.of_int 7))' > main.ml
opam exec --switch=5.4.0+ox -- ocamlfind ocamlopt -package zarith -linkpkg verified.mli verified.ml main.ml -o demo
./demo
```

The standalone LeanOx [Dune rules](https://github.com/querygraph/leanox/blob/58f7c4283a417af584f0726be14c4af596cbbfee/examples/verified_access/dune)
show how to declare both files as targets of one action. The Vermod CLI also
checks the export with slean in OxCaml mode. The original Dune path can run
independently of Rust.

## Rust surface and limits

| Lean | Generated Rust |
| --- | --- |
| `Nat` | `vermod::Nat` (BigUint), with an 8,000,000-bit execution budget |
| Proven bounded entry | `MachineNat::new(n)?` or a canonical decimal parser, inclusive maximum 2^62−1 or 2^30−1 |
| `Bool`, `String`, `Char` | `bool`, UTF-8 `String`, Unicode scalar `char` |
| `Prod`, `Option`, `List`, `Array` | Tuple, `Option<T>`, `Vec<T>`, `Vec<T>` with distinct Lean codecs |
| Structure, inductive | Struct, enum, `Box` on recursive links |
| Generic parameter | `Rc<T>` for a shared payload with a fresh witness per parameter per call |
| Function | Curried `Rc<dyn Fn(A) -> B>` with owned, static captures |

Only the selected entry is narrowed. Intermediate arithmetic stays in Nat.
Runtime invariant failures, callback panics and resource exhaustion are host
failures. Keep callbacks pure and total. Construct local callbacks inside
each worker. The generator gives them no blanket thread-safety guarantee.

The frontend supports the pinned LeanOx fragment. The Rust backend rejects
unsupported opaque operations, proof eliminations, indexed or dependent public
data, inherited records and dependent callbacks. It implements a subset of
Init primitives. Generated evaluation and recursive codecs use native stack.
Bound external input size and nesting in the host. Validate the specific
module on its real workloads before relying on its performance. Publication
currently requires Unix and keeps previous version directories until the
build directory is cleaned.

## Compare builds

Use `vermod compare first/report.json second/report.json` to compare the
literal request digest, transitive input digests, checked export, normalized
declaration types, schemas, bounds and assumptions. This targets one shared
elaboration. Different exports require a checked comparison of their terms.
Worker counts, host artifacts and build-tool fingerprints are reported separately.

`make test` writes `_build/rust-observations.json` and
`_build/oxcaml-observations.json`. For your own components, implement a
line-oriented adapter that accepts `[qualifiedEntry,arguments]` and prints
one JSON result. [The runner](shared/vermod/compare.py) withholds the expected
values. To retain results with the relevant build reports, run

```sh
python3 -B tools/observe.py cases.jsonl ./adapter module/report.json --out observed.json
```

For a stateful application include initial state and compare the projected state
and response after every action. See the [refinement law](shared/vermod/DESIGN.md#compare-complete-applications).
