#!/usr/bin/env bash
# Fails when a v1 release is missing a keystore secret. Reads the four
# ANDROID_* variables from the environment and never prints their values.
set -euo pipefail

environment="${1:?usage: require-signing-secrets.sh <production|staging>}"

missing=0
for name in ANDROID_KEYSTORE_BASE64 ANDROID_KEYSTORE_PASSWORD ANDROID_KEY_ALIAS ANDROID_KEY_PASSWORD; do
  if [[ -z "${!name:-}" ]]; then
    echo "::error::Secret ${name} is empty or missing in the '${environment}' environment. See docs/release-signing.md."
    missing=1
  fi
done
exit "${missing}"
