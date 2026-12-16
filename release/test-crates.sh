#!/bin/sh
# Run after make test, with the two .crate files as arguments.
set -eu
root=$(pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for archive in "$@"; do
    tar xzf "$archive" -C "$work"
done
mv "$work"/vermod-build-[0-9]* "$work/vermod-build"
mv "$work"/vermod-[0-9]* "$work/vermod"
cp -R conformance shared tests tools "$work/"
mkdir "$work/_build"
cp _build/scheduler.ndjson "$work/_build/"
export LEANOX_ROOT="${LEANOX_ROOT:-$root/../leanox}"
export PATH="$root/_build:$PATH"
unset VERMOD_BRIDGE
export CARGO_TARGET_DIR="$work/target"
cd "$work"
cargo +stable test --locked --manifest-path vermod-build/Cargo.toml
cargo +stable build --locked --manifest-path vermod-build/Cargo.toml
cargo +stable test --locked --manifest-path vermod/Cargo.toml
cargo +stable test --offline --manifest-path conformance/Cargo.toml
cargo +stable build --offline --manifest-path conformance/Cargo.toml --examples
opam exec --switch="${SWITCH:-5.4.0+ox}" -- python3 -B tests/conformance.py
python3 -B tests/consumer.py
reference=$("$root/target/debug/examples/artifacts")
packaged=$(target/debug/examples/artifacts)
for module in access quota scheduler generic steps extra; do
    cmp "$reference/$module/verified.rs" "$packaged/$module/verified.rs"
done
echo 'All six generated Rust sources match the Git build.'
