#!/bin/bash
# Invoked on Linux by bridge/vermod-antt. The input is the Rattle library and
# the generated exhaustive check, with relative names selected by the driver.
set -euo pipefail
umask 077
test "$(uname -sm)" = "Linux x86_64"
repo=$1
revision=$2
compiler=${3:-"$repo/rattle/build/rattle"}
bazel=${4:-bazel}
jobs=$5
cache=${6:-"$HOME/.cache/vermod/$revision"}
test -x "$compiler" || { echo "Missing bootstrapped compiler $compiler" >&2; exit 1; }
test "$("$bazel" --version)" = "bazel 9.3.1" || { echo "Use Bazel 9.3.1" >&2; exit 1; }
test "$(git -C "$repo" rev-parse --verify "$revision^{commit}")" = "$revision"
mkdir -p "$cache"
cd "$cache"
exec 9>.lock
flock -x 9
tmp=$(mktemp -d "$PWD/incoming.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
if ! test -e rattle-src; then
    # Keep Bazel's generated files and the example outside the user's
    # checkout. Only this private copy needs a writable workspace.
    git clone -q --no-checkout --no-local "$repo" "$tmp/rattle-src"
    git -C "$tmp/rattle-src" checkout --quiet --detach "$revision"
    mv "$tmp/rattle-src" rattle-src
fi
test "$(git -C rattle-src rev-parse HEAD)" = "$revision"
git -C rattle-src diff --exit-code --quiet HEAD -- || { echo "Modified Rattle sources in $cache" >&2; exit 1; }
cd rattle-src/rattle
test ! -e user.bazelrc
mkdir -p build vermod
digest() { sha256sum "$1" | cut -d' ' -f1; }
binary=$(digest "$compiler")
if ! test -x build/rattle || test "$(digest build/rattle)" != "$binary"; then
    install -m 755 "$compiler" "$tmp/compiler"
    mv "$tmp/compiler" build/rattle
fi
# The cache belongs to this driver. Refuse an unexpected existing tree.
if test -e vermod/memory; then
    test -f vermod/memory/.vermod-staging
    mv vermod/memory "$tmp/previous"
fi
mkdir "$tmp/policy"
tar -xf - -C "$tmp/policy"
touch "$tmp/policy/.vermod-staging"
mv "$tmp/policy" vermod/memory
# Do not read caller options, use a release proof cache or skip a phase.
"$bazel" --batch --host_jvm_args=-Xmx1500m --ignore_all_rc_files build \
    --@rules_rust//rust/toolchain/channel=nightly --incompatible_strict_action_env \
    --sandbox_default_allow_network=false --lockfile_mode=error \
    --jobs="$jobs" --local_resources=cpu="$jobs" --noshow_progress --color=no --curses=no \
    //vermod/memory:memory_policy //vermod/memory/check:check_rows >&2
test "$(digest build/rattle)" = "$binary"
test "$(digest "$compiler")" = "$binary"
git diff --exit-code --quiet HEAD --
echo "$binary  rattle"
cd vermod/memory
sha256sum BUILD.bazel src/lib.rt specs/Lib.antt proofs/Lib.antt \
    check/BUILD.bazel check/src/main.rt check/proofs/Lib.antt
cd ../../bazel-bin/vermod/memory
for phase in contracts theorem typing; do
    test -s "memory_policy.$phase"
    sha256sum "memory_policy.$phase"
done
test -s check/check_rows.verdict
test ! -e check/check_rows.verdict.axioms
sha256sum check/check_rows.verdict
./check/check_rows >&2
