# The Rattle and Vox pair

This backend checks the TypeSec memory policy and its parallel search
client. The [request](memory/request.json) pins three rules, the two
implementations’ proof inputs and the exact shared law. Its finite
interface has 16 label pairs, 32 combinations of eligibility facts and
four disclosure decisions. It is independent of the Lean bridge.
General Lean requests still use [the original backends](../USAGE.md).

## Run the pair

Use Python 3.10 or newer, Rust with edition 2024 and rustfmt, and the
OxCaml 5.4.0+ox environment from [The Vox Guide](https://firstpair.org/read/vox/).
Install the `aurox` library and `vox` command from Vox 0.3.0. Put the
[AnTT proof tools](https://github.com/querygraph/vox/blob/v0.3.0/GUIDE.md#configure-antt-once)
on an x86-64 Linux machine. You need both `antt` and `antt-core`.
Keep the host Git checkout of Rattle in `RATTLE`.

The Rattle phase uses the same upstream revision,
`3237c1496bb7566637d2bacf51c67d8c984d4e56`. Use its existing
`rattle/build/rattle` executable. If you lack it, follow the
[upstream compiler instructions](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md).
The Linux environment also needs Bash, Git, tar, coreutils, flock,
Bazel 9.3.1 and access to Bazel’s module dependencies. The driver
never starts a compiler bootstrap.

On Linux, with the tools in their usual locations, use

```sh
export RATTLE="$HOME/src/rattle"
export ANTT="$RATTLE/antt/target/release/antt"
export ANTT_CORE="$RATTLE/antt/target/release/antt-core"
export VOX_ROOT="$HOME/src/vox"
eval "$(opam env --switch=5.4.0+ox --set-switch)"
vox --version
make antt
```

On macOS, set the Linux locations **before** the final two commands.
These are examples. Substitute your own container and paths. The
container needs the pinned Git objects. It need not contain OxCaml.

```sh
export ANTT_CONTAINER=my-linux-container
export ANTT=/opt/bin/antt
export ANTT_CORE=/opt/bin/antt-core
export VERMOD_LINUX_ROOT=/workspace
export VERMOD_RATTLE_BIN=/workspace/rattle/build/rattle
export VERMOD_BAZEL=/opt/bin/bazel
```

`VERMOD_RATTLE_CONTAINER` overrides the container for the Rattle
phase alone. Set `VERMOD_LINUX_USER` to select a user in that container.
The default private workspace is `$HOME/.cache/vermod/<revision>` on
the Linux machine. Give `VERMOD_RATTLE_CACHE` an **absolute, dedicated**
path to relocate it. Bazel checks the upstream libraries there and
reuses valid outputs on subsequent runs. The checkout and compiler
you supply stay in place. Use a machine with sufficient disk and memory
for the upstream core library. No such tools run in the deployed client.

To check the actual files from a TypeSec checkout, run from Vermod

```sh
ts=../typesec
bridge/vermod-antt build \
  --client "$ts/oxcaml/vox/recall.ml" \
  --rust "$ts/crates/typesec-memory/src/verified.rs" \
  --oxcaml "$ts/oxcaml/memory/verified.ml" \
  --out _build/antt -j 4
cat _build/antt/observations.txt
cat _build/antt/check_rows.rt
```

The source CLI exposes the same options after `vermod antt`. Use
`check` without `--out` to print the report. Set `VERMOD_ANTT` if you
install the driver away from the source CLI. The standalone Python
driver needs neither a Lean compiler nor a Cargo build of Vermod.

## What the report means

1. The [observer](memory/observe.rs) evaluates the Rust-compatible
   bodies of the [Rattle source](memory/src/lib.rt) after removal of
   the three contract annotations. These 52 answers are proposals.
   [One renderer](tables.py) specializes them to exhaustive native
   tables. Both compilers run observers over the resulting modules.
2. The [Rattle build](check-rattle.sh) checks the actual total
   functions against [the specification](memory/specs/Lib.antt).
   A second crate calls them on every input and would return the
   one-based position of the first mismatch. Its contract requires
   zero. Rattle must prove that contract, issue a whole-program
   verdict and execute the binary successfully. The local targets
   allow no axioms, foreign calls or skipped proofs. The upstream
   sliced core lists some unproved modules. A binary requiring an
   omitted proof cannot obtain that verdict.
3. [Vox](https://github.com/querygraph/vox) checks the actual
   `verified.ml` table and `recall.ml` caller in a fresh native build.
   The **same** AnTT definitions enter [the additional law](memory/Law.antt).
   The reported type must match the reviewed type. Both kernels must
   accept 81 recall claims and this law, without axioms or native
   answers. The proof covers the finite policy, interpretation of
   the typed decisions and ordered search on a frozen ranking.
4. The driver publishes the two modules, OCaml interface, observations,
   closed Rattle client, assembled AnTT source and report under one
   link after success. A failed run leaves the previous version intact.
   Compilers, extraction, observers, staging, the mapping of levels to
   ranks and the truth of input facts remain trusted. The guarantee
   about a prefix excludes timing, logs and changes to the ranking.

Run `make antt-test RECALL=../typesec/oxcaml/vox/recall.ml` for a
fresh check plus rejection tests. They change the Rattle function,
a table answer and the OxCaml reporting argument independently. Each
must fail at the intended obligation. The original tutorial and
`make test LEANOX=.deps/leanox` remain separate.
