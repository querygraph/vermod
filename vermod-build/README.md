# vermod-build

Check a Lean module and its required laws, audit the assumptions and generate
typed Rust or OxCaml code. Includes the `vermod` command and the Cargo build
script API.

Install the [Vermod bridge](https://github.com/querygraph/vermod/blob/v0.1.0/USAGE.md)
in an OxCaml switch and put `vermod-export` on PATH, or set `VERMOD_BRIDGE`.
The command `vermod init proofs` creates a small source bundle and a request.
Add `vermod = "0.1"` to dependencies and `vermod-build = "0.1"` to build dependencies.

```rust,ignore
// build.rs
fn main() {
    vermod_build::generate("proofs", "proofs/module.json", "rule").unwrap();
}
```

```rust,ignore
mod rule {
    include!(concat!(env!("OUT_DIR"), "/rule/verified.rs"));
}
```

The crates.io distribution bundles the pinned slean kernel and export reader
as private modules under the Apache License 2.0. The repository uses the same
upstream sources as Git dependencies. See the [release process](https://github.com/querygraph/vermod/blob/v0.1.0/release/README.md).
