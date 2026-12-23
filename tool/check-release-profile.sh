#!/usr/bin/env bash
# Fails when the release build of the Rust core would not be what `[profile.release]` says:
# fat LTO, on a unit that is a cdylib alone, unwinding on panic.
#
# cargo skips LTO, with no warning, for a unit that also builds an rlib, and `gatuno-ffi`
# declares one for its integration tests. The Android build therefore passes
# `--crate-type cdylib` (RUST_CARGO_ARGS in the build logic). Nothing else fails when that flag
# or the profile is lost: the library only gets bigger (#648).
#
# The check asks cargo for the unit graph of the command the Gradle task runs, read from the
# build logic, so it compiles nothing. `--unit-graph` is an unstable cargo option, enabled here
# with RUSTC_BOOTSTRAP for this one command. If a toolchain bump removes or changes it, this
# check fails: replace it then, do not delete it.
#
# Usage: check-release-profile.sh [file with RUST_CARGO_ARGS]
set -euo pipefail

cd "$(dirname "$0")/.."
tasks="${1:-android-native/build-logic/src/main/kotlin/RustCoreTasks.kt}"

line=$(grep -E '^internal val RUST_CARGO_ARGS = listOf\(.*\)$' "$tasks" || true)
if [ -z "$line" ]; then
    echo "RUST_CARGO_ARGS is not a one-line listOf(...) in $tasks" >&2
    exit 1
fi
mapfile -t args < <(grep -oE '"[^"]*"' <<< "$line" | tr -d '"')

graph=$(RUSTC_BOOTSTRAP=1 cargo "${args[@]}" --release -Z unstable-options --unit-graph)

python3 -I -c '
import json, sys

units = [u for u in json.load(sys.stdin)["units"] if u["target"]["name"] == "gatuno_ffi" and u["mode"] == "build"]
if len(units) != 1:
    sys.exit(f"expected one build unit of gatuno_ffi, found {len(units)}")
unit = units[0]
found = {
    "crate types": unit["target"]["crate_types"],
    "lto": unit["profile"]["lto"],
    "panic": unit["profile"]["panic"],
}
wanted = {"crate types": ["cdylib"], "lto": "fat", "panic": "unwind"}
wrong = [f"{name} is {found[name]!r}, expected {wanted[name]!r}" for name in wanted if found[name] != wanted[name]]
if wrong:
    sys.exit("the release build of gatuno-ffi: " + "; ".join(wrong) + ". See [profile.release] in Cargo.toml and RUST_CARGO_ARGS.")
' <<< "$graph"
