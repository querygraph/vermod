# Vermod Cargo registry

This read-only sparse index serves [Vermod releases](https://github.com/querygraph/vermod/releases).
Add the following table to your project’s `.cargo/config.toml`.

```toml
[registries.vermod]
index = "sparse+https://raw.githubusercontent.com/querygraph/vermod/cargo/"
```

Install the command directly from the index.

```sh
cargo +stable install --locked --index sparse+https://raw.githubusercontent.com/querygraph/vermod/cargo/ --version 0.1.0 vermod-build
```

See [the guide](https://github.com/querygraph/vermod/blob/main/USAGE.md) for the bridge and Cargo build script.
