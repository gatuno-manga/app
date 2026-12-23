#!/usr/bin/env bash
# Shows that tool/check-release-features.sh fails when it must (#562): on a build that enables
# `test-roots` of gatuno-http, on a fixture where a crate other than gatuno-http declares
# `test-roots` and a sibling enables it, and on a fixture where a [dependencies] entry enables
# `test-support`. A control fixture that enables both through [dev-dependencies] only must pass.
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

expect 1 '^gatuno-http v[^|]*: test-roots$' \
  'a build that enables test-roots of gatuno-http fails' \
  --features gatuno-http/test-roots
expect 1 '^fixture-transport v[^|]*: test-roots$' \
  'a crate other than gatuno-http with test-roots enabled fails' \
  --manifest-path "$fixtures/unified-test-roots/Cargo.toml"
expect 1 '^fixture-capability v[^|]*: test-support$' \
  'a [dependencies] entry that enables test-support fails' \
  --manifest-path "$fixtures/dependency-test-support/Cargo.toml"
expect 0 '' \
  'test-roots and test-support through [dev-dependencies] only pass' \
  --manifest-path "$fixtures/dev-only/Cargo.toml"

exit "$failed"
