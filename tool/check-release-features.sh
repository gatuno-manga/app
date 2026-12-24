#!/usr/bin/env bash
# Fails when the release build of gatuno-ffi resolves a cargo feature that exists for tests:
# `test-roots` (extra root certificates, #562 and #331 decision 35) or `test-support` (test
# constructors and scripted seams, which skip the verifier, #591) of any crate, or tokio's
# `test-util`. They enter through [dev-dependencies] or the command line of a test run only.
#
# It reads the features cargo resolves for gatuno-ffi over normal and build dependencies (what a
# release build compiles; dev-dependencies are left out) for every target, and compares each
# feature name exactly. It resolves twice:
#   - with the default features of gatuno-ffi, the release build;
#   - with every feature of gatuno-ffi (`--all-features`), so a feature of gatuno-ffi that
#     forwards to a test-only feature of a dependency fails even while nothing enables it. The
#     Android build passes features of gatuno-ffi (`--features gatuno-ffi/test-probes` in debug).
# It also fails when a feature or a crate that #666 took out of the release build comes back
# (`aws_lc_features` and `aws_lc_crates` below): the aws-lc provider (1.1 MB), the
# `cargo-metadata` feature of uniffi and the `regex` feature of android_logger. Each is named as
# `crate:feature` so another crate's feature of the same name does not trip it.
# Not covered: a `--features <dependency>/<feature>` typed on a cargo command line, which no
# manifest records (the Gradle cargo arguments in android-native/build-logic are reviewed by
# hand). Pass the same arguments to this script to check such a build.
#
# usage: tool/check-release-features.sh [cargo tree arguments]
#   The arguments go to `cargo tree` unchanged, in both resolutions: `--manifest-path
#   <Cargo.toml>` checks another workspace (the fixtures of tool/test-release-features.sh),
#   `--features <list>` a build with more features.
# exit: 0 clean; 1 a test-only feature is in the build; 2 the build could not be resolved.
set -euo pipefail

banned='test-roots test-support test-util'
# `crate:feature` pairs and crates that must not be in the release build (#666). The provider is
# `ring`: the `aws-lc-rs` features of rustls, tokio-rustls and hyper-rustls, or the crates
# themselves, put aws-lc back. The other two only add build time and 54 KB.
trimmed='rustls:aws-lc-rs rustls:aws_lc_rs tokio-rustls:aws-lc-rs tokio-rustls:aws_lc_rs hyper-rustls:aws-lc-rs hyper-rustls:aws_lc_rs rustls:fips uniffi:cargo-metadata android_logger:regex'
trimmed_crates='aws-lc-sys aws-lc-rs aws-lc-fips-sys'

cd "$(dirname "$0")/.."

# resolved <label> [cargo tree arguments]: prints `<label>: <crate>: <feature>` per finding.
resolved() {
  local label="$1" tree
  shift
  if ! tree=$(cargo tree --locked -p gatuno-ffi -e normal,build --target all --prefix none -f '{p}|{f}' "$@"); then
    echo 'cargo could not resolve the release build of gatuno-ffi' >&2
    return 2
  fi
  if ! grep -q '^gatuno-ffi v' <<< "$tree"; then
    echo 'gatuno-ffi is not in the resolved build' >&2
    return 2
  fi
  # One line per crate: `name version (path)|feature,feature`, with ` (*)` after a repeated crate.
  awk -F'|' -v banned="$banned" -v label="$label" '
    BEGIN { count = split(banned, names, " "); for (i = 1; i <= count; i++) test_only[names[i]] = 1 }
    {
      sub(/ \(\*\)$/, "", $2)
      count = split($2, features, ",")
      for (i = 1; i <= count; i++) if (features[i] in test_only) print label ": " $1 ": " features[i]
    }' <<< "$tree" | sort -u
}

# trimmed_back <label> [cargo tree arguments]: prints `<label>: <crate>: <feature>` per finding.
trimmed_back() {
  local label="$1" tree
  shift
  tree=$(cargo tree --locked -p gatuno-ffi -e normal,build --target all --prefix none -f '{p}|{f}' "$@") || return 2
  awk -F'|' -v pairs="$trimmed" -v crates="$trimmed_crates" -v label="$label" '
    BEGIN {
      count = split(pairs, entries, " ")
      for (i = 1; i <= count; i++) { split(entries[i], parts, ":"); wanted[parts[1] ":" parts[2]] = 1 }
      count = split(crates, names, " ")
      for (i = 1; i <= count; i++) banned_crate[names[i]] = 1
    }
    {
      sub(/ \(\*\)$/, "", $2)
      split($1, id, " ")
      if (id[1] in banned_crate) print label ": " id[1] ": (the crate)"
      count = split($2, features, ",")
      for (i = 1; i <= count; i++) if ((id[1] ":" features[i]) in wanted) print label ": " id[1] ": " features[i]
    }' <<< "$tree" | sort -u
}

found=$(resolved 'default features' "$@") || exit 2
every=$(resolved 'all features of gatuno-ffi' --all-features "$@") || exit 2
found+="${found:+${every:+$'\n'}}$every"
back=$(trimmed_back 'default features' "$@") || exit 2
back_all=$(trimmed_back 'all features of gatuno-ffi' --all-features "$@") || exit 2
found+="${found:+${back:+$'\n'}}$back"
found+="${found:+${back_all:+$'\n'}}$back_all"

if [ -n "$found" ]; then
  echo "$found" >&2
  echo 'a test-only feature, or a feature or crate that #666 removed, reached the release build of gatuno-ffi' >&2
  exit 1
fi
