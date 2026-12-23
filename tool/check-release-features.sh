#!/usr/bin/env bash
# Fails when the release build of gatuno-ffi resolves a cargo feature that exists for tests:
# `test-roots` (extra root certificates, #562 and #331 decision 35) or `test-support` (test
# constructors and scripted seams, which skip the verifier, #591) of any crate, or tokio's
# `test-util`. They enter through [dev-dependencies] or the command line of a test run only.
#
# It reads the features cargo resolves for gatuno-ffi over normal and build dependencies (what a
# release build compiles; dev-dependencies are left out) for every target, and compares each
# feature name exactly.
#
# usage: tool/check-release-features.sh [cargo tree arguments]
#   The arguments go to `cargo tree` unchanged: `--manifest-path <Cargo.toml>` checks another
#   workspace (the fixtures of tool/test-release-features.sh), `--features <list>` a build with
#   more features.
# exit: 0 clean; 1 a test-only feature is in the build; 2 the build could not be resolved.
set -euo pipefail

banned='test-roots test-support test-util'

cd "$(dirname "$0")/.."

if ! tree=$(cargo tree --locked -p gatuno-ffi -e normal,build --target all --prefix none -f '{p}|{f}' "$@"); then
  echo 'cargo could not resolve the release build of gatuno-ffi' >&2
  exit 2
fi
if ! grep -q '^gatuno-ffi v' <<< "$tree"; then
  echo 'gatuno-ffi is not in the resolved build' >&2
  exit 2
fi

# One line per crate: `name version (path)|feature,feature`, with ` (*)` after a repeated crate.
found=$(awk -F'|' -v banned="$banned" '
  BEGIN { count = split(banned, names, " "); for (i = 1; i <= count; i++) test_only[names[i]] = 1 }
  {
    sub(/ \(\*\)$/, "", $2)
    count = split($2, features, ",")
    for (i = 1; i <= count; i++) if (features[i] in test_only) print $1 ": " features[i]
  }' <<< "$tree" | sort -u)

if [ -n "$found" ]; then
  echo "$found" >&2
  echo 'a test-only feature reached the release build of gatuno-ffi' >&2
  exit 1
fi
