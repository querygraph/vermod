# Releasing Vermod

Cut both Cargo packages and the opam archive from one clean commit.
Update the versions and guide links together. Use Python 3.11+ for these
packaging scripts, stable Rust, the pinned LeanOx checkout and an OxCaml
switch. Run from the repository root.

## Cargo

The runtime is a normal workspace package. The builder uses five
unpublished slean crates from a single Git revision. The registry package
includes their source as private modules, preserving the upstream notice
and license. The staging script adjusts Rust paths, moves a private API
example into a unit test and copies the CLI templates into the package.
Review the registry dependencies against the five upstream manifests when
updating the pin.

```sh
make test
dist=$(mktemp -d)
python3 release/stage-crate.py "$dist/build"
export CARGO_TARGET_DIR="$dist/target"
cargo +stable package --locked -p vermod
cargo +stable package --locked --manifest-path "$dist/build/Cargo.toml"
sh release/test-crates.sh "$dist/target/package/"*.crate
cargo +stable publish --locked --dry-run -p vermod
cargo +stable publish --locked --dry-run --manifest-path "$dist/build/Cargo.toml"
```

The tests unpack the registry archives, run the generated clients, check
rejected contracts and compare six generated Rust modules byte for byte
with the Git build. Keep these archives as release assets. To publish to
crates.io, authenticate with `cargo login` and repeat the two publish commands
without `--dry-run`. Check the versions and checksums against the registry.

## Project Cargo registry

The [cargo branch](https://github.com/querygraph/vermod/tree/cargo) is a
read-only [sparse index](https://doc.rust-lang.org/cargo/reference/registry-index.html).
After uploading the two crates to the GitHub release, append the records in
a separate checkout of that branch.

```sh
git worktree add --detach "$dist/index" origin/cargo
python3 release/index-crates.py "$dist/index" "$dist/target/package/"*.crate
git -C "$dist/index" diff
```

Commit and push the index to `origin HEAD:cargo`. Test the install command in
the [README](../README.md#install-a-release) and the [consumer](../USAGE.md#cargo)
from outside this workspace. The index points at the exact release files
and records the SHA-256 of each one.

## opam

```sh
python3 release/stage-opam.py "$dist" --leanox ../leanox
opam lint "$dist"/packages/vermod/*/opam
```

The tarball contains the OCaml build inputs at HEAD and the LeanOx files
from the revision in the Makefile. The build needs no network, Rust,
Lean installation or Git checkout. The opam metadata includes SHA-256
and SHA-512 of the archive.

Attach the tarball and both .crate files to the matching GitHub release
tag. Copy the generated `packages/` entry to the project's `opam` branch
and test `opam install --with-test vermod.0.1.0` in an OxCaml switch with
that repository enabled. Submit the same entry in a pull request against
[ocaml/opam-repository](https://github.com/ocaml/opam-repository/blob/master/CONTRIBUTING.md).
