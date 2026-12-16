# vermod

The Rust runtime for [Vermod](https://github.com/querygraph/vermod) libraries.
Use `vermod-build` in `build.rs` to check Lean contracts and generate a typed
Rust module. The runtime contains the codecs, arbitrary-precision natural
numbers, bounded integer interface and evaluator. It has no dependency on a
Lean or OxCaml installation at runtime.

```toml
[dependencies]
vermod = "0.1"

[build-dependencies]
vermod-build = "0.1"
```

See the [consumer guide](https://github.com/querygraph/vermod/blob/v0.1.0/USAGE.md)
for setup, supported types and the trust boundary.
