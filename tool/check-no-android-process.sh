#!/usr/bin/env bash
# Fails when any AndroidManifest.xml of the native app sets android:process
# (single process, #331 decision 8).
#
# usage: tool/check-no-android-process.sh [--require-merged]
#   Scans every source manifest under android-native/ and every merged manifest
#   found under android-native/**/build/intermediates. A dependency can add a
#   component with android:process through manifest merging, so the merged
#   manifests are the authoritative input when they exist.
#   --require-merged: also fail when the :app debug and release merged manifests
#   are missing. CI must run `:app:processDebugMainManifest` and
#   `:app:processReleaseMainManifest` first.
# exit: 0 clean; 1 android:process or unparseable manifest; 2 usage or missing
#   merged manifests.
set -euo pipefail

require_merged=0
case "${1:-}" in
  "") ;;
  --require-merged) require_merged=1 ;;
  *) echo "usage: $0 [--require-merged]" >&2; exit 2 ;;
esac
[ "$#" -le 1 ] || { echo "usage: $0 [--require-merged]" >&2; exit 2; }

root="$(cd "$(dirname "$0")/.." && pwd)"
native="$root/android-native"

manifests=()
while IFS= read -r f; do manifests+=("$f"); done < <(
  find "$native" -name AndroidManifest.xml -not -path '*/build/*' -not -path '*/.gradle/*' | sort
  find "$native" -path '*/build/intermediates/merged_manifest*' -name AndroidManifest.xml | sort
)

if [ "$require_merged" -eq 1 ]; then
  for variant in debug release; do
    found=$(find "$native/app/build/intermediates/merged_manifests" -path "*/$variant*" -name AndroidManifest.xml 2>/dev/null | head -n 1)
    if [ -z "$found" ]; then
      echo "missing merged manifest for the :app $variant variant; run :app:process${variant^}MainManifest first" >&2
      exit 2
    fi
  done
fi

[ "${#manifests[@]}" -gt 0 ] || { echo "no AndroidManifest.xml under $native" >&2; exit 2; }

python3 -I - "${manifests[@]}" <<'PY'
import sys
import xml.parsers.expat

ANDROID_NS = "http://schemas.android.com/apk/res/android"
failed = False
for path in sys.argv[1:]:
    parser = xml.parsers.expat.ParserCreate(namespace_separator=" ")
    def start(name, attrs, parser=parser, path=path):
        global failed
        if f"{ANDROID_NS} process" in attrs:
            print(f"{path}:{parser.CurrentLineNumber}: android:process on <{name}>", file=sys.stderr)
            failed = True
    parser.StartElementHandler = start
    try:
        with open(path, "rb") as handle:
            parser.ParseFile(handle)
    except xml.parsers.expat.ExpatError as error:
        print(f"{path}: cannot parse manifest: {error}", file=sys.stderr)
        failed = True
sys.exit(1 if failed else 0)
PY
echo "ok: no android:process in ${#manifests[@]} manifests"
