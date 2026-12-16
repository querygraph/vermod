# Vermod Cargo registry

This read-only sparse index serves [Vermod releases](https://github.com/querygraph/vermod/releases).
Add the following table to your project’s `.cargo/config.toml`.

```toml
[registries.vermod]
index = "sparse+https://raw.githubusercontent.com/querygraph/vermod/cargo/"
```

Install the command with `cargo install --registry vermod --locked vermod-build`.
See [the guide](https://github.com/querygraph/vermod/blob/main/USAGE.md) for the bridge and Cargo build script.
