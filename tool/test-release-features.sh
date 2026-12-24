#!/usr/bin/env bash
# Shows that tool/check-release-features.sh fails when it must (#562): on a build that enables
# `test-roots` of gatuno-http, on a fixture where a crate other than gatuno-http declares
# `test-roots` and a sibling enables it, and on a fixture where a [dependencies] entry enables
# `test-support`. A fourth fixture has a non-default feature of gatuno-ffi that forwards to
# `test-roots` of a dependency: only the resolution with every feature of gatuno-ffi sees it.
# A control fixture that enables both through [dev-dependencies] only must pass.
# The fixtures are the small workspaces under tool/fixtures/release-features/.
#
# usage: tool/test-release-features.sh
# exit: 0 every case behaved as expected; 1 otherwise.
set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
guard="$root/tool/check-release-features.sh"
fixtures="$root/tool/fixtures/release-features"
failed=0

# expect <status> <line the guard must print, or ''> <case name> [guard arguments]
expect() {
  local status="$1" line="$2" name="$3" output actual
  shift 3
  output=$("$guard" "$@" 2>&1)
  actual=$?
  if [ "$actual" -ne "$status" ]; then
    echo "FAIL $name: the guard exited $actual, expected $status" >&2
    echo "$output" >&2
    failed=1
  elif [ -n "$line" ] && ! grep -qE "$line" <<< "$output"; then
    echo "FAIL $name: the guard did not report '$line'" >&2
    echo "$output" >&2
    failed=1
  else
    echo "ok   $name (exit $actual)"
  fi
}

expect 1 '^default features: gatuno-http v[^|]*: test-roots$' \
  'a build that enables test-roots of gatuno-http fails' \
  --features gatuno-http/test-roots
expect 1 '^default features: fixture-transport v[^|]*: test-roots$' \
  'a crate other than gatuno-http with test-roots enabled fails' \
  --manifest-path "$fixtures/unified-test-roots/Cargo.toml"
expect 1 '^default features: fixture-capability v[^|]*: test-support$' \
  'a [dependencies] entry that enables test-support fails' \
  --manifest-path "$fixtures/dependency-test-support/Cargo.toml"
expect 1 '^all features of gatuno-ffi: fixture-transport v[^|]*: test-roots$' \
  'a non-default feature of gatuno-ffi that forwards to test-roots fails' \
  --manifest-path "$fixtures/forwarding-feature/Cargo.toml"
forwarded=$("$guard" --manifest-path "$fixtures/forwarding-feature/Cargo.toml" 2>&1)
if grep -q '^default features:' <<< "$forwarded"; then
  echo 'FAIL the forwarding fixture is caught with default features, so it proves nothing' >&2
  failed=1
fi
expect 0 '' \
  'test-roots and test-support through [dev-dependencies] only pass' \
  --manifest-path "$fixtures/dev-only/Cargo.toml"

# The features and crates #666 took out of the release build (the aws-lc provider, `cargo-metadata`
# of uniffi, `regex` of android_logger). The fixtures use path crates of those names.
expect 1 '^default features: rustls: aws-lc-rs$' \
  'the aws-lc-rs feature of rustls fails' \
  --manifest-path "$fixtures/aws-lc-feature/Cargo.toml"
expect 1 '^default features: aws-lc-sys: \(the crate\)$' \
  'the crates aws-lc-rs and aws-lc-sys fail' \
  --manifest-path "$fixtures/aws-lc-crate/Cargo.toml"
expect 1 '^default features: uniffi: cargo-metadata$' \
  'the cargo-metadata feature of uniffi fails' \
  --manifest-path "$fixtures/uniffi-cargo-metadata/Cargo.toml"
expect 1 '^default features: android_logger: regex$' \
  'the regex feature of android_logger fails' \
  --manifest-path "$fixtures/android-logger-regex/Cargo.toml"
expect 0 '' \
  'ring, uniffi without cargo-metadata and android_logger without regex pass' \
  --manifest-path "$fixtures/ring-only/Cargo.toml"

exit "$failed"
