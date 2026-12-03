#!/usr/bin/env bash
# Host-JVM pass for ADR 0002. Run inside `nix develop` from the repo root:
#   nix develop --command docs/decisions/0002/run-host.sh [out-dir]
# Needs kotlinc and the JNA jar: set KOTLINC and JNA_JAR (or use `nix shell nixpkgs#kotlin nixpkgs#jna`).
set -euo pipefail
cd "$(dirname "$0")"
OUT="${1:-/tmp/newtype-spike-out}"
KOTLINC="${KOTLINC:-kotlinc}"
JNA_JAR="${JNA_JAR:?set JNA_JAR to the path of jna-*.jar}"
# One shared target dir: dependencies (uniffi, bindgen) compile once; each candidate then times only
# the fixture crate's own rebuild, which is where the candidates differ.
export CARGO_TARGET_DIR="$OUT/target"
mkdir -p "$OUT"
cargo build --release --locked --lib --features nt
cargo build --release --locked --bin uniffi-bindgen --features nt
cp "$CARGO_TARGET_DIR/release/uniffi-bindgen" "$OUT/uniffi-bindgen"
: > "$OUT/build-times.csv"
: > "$OUT/sizes.csv"

timed() { # label, command...
    local label="$1"; shift
    local start; start=$(date +%s.%N)
    "$@"
    printf '%s,%.1f\n' "$label" "$(echo "$(date +%s.%N) - $start" | bc)" >> "$OUT/build-times.csv"
}

for cand in a b c d; do
    case "$cand" in a|b) feature=nt;; c) feature=rec;; d) feature=raw;; esac
    # Three forced rebuilds of the fixture crate (dependencies stay cached); the ADR reports the median.
    for _ in 1 2 3; do
        touch src/lib.rs
        timed "$cand,cargo-build" cargo build --release --locked --lib --features "$feature"
    done
    lib="$CARGO_TARGET_DIR/release/libnewtype_spike.so"
    rm -rf "$OUT/gen-$cand" "$OUT/classes-$cand"
    timed "$cand,bindgen" "$OUT/uniffi-bindgen" \
        generate --no-format --library "$lib" --language kotlin --config "uniffi-$cand.toml" --out-dir "$OUT/gen-$cand"
    timed "$cand,kotlinc" "$KOTLINC" -nowarn -cp "$JNA_JAR" -d "$OUT/classes-$cand" \
        harness/Bench.kt harness/Main.kt "harness/$cand/Adapter.kt" "$OUT/gen-$cand/spike/$cand/newtype_spike.kt"
    printf '%s,%s,%s,%s\n' "$cand" \
        "$(wc -l < "$OUT/gen-$cand/spike/$cand/newtype_spike.kt")" \
        "$(wc -c < "$OUT/gen-$cand/spike/$cand/newtype_spike.kt")" \
        "$(du -sb "$OUT/classes-$cand" | cut -f1)" >> "$OUT/sizes.csv"
    mkdir -p "$OUT/lib-$cand" && cp "$lib" "$OUT/lib-$cand/"
done
# BUILD_ONLY=1 stops after compiling the harness (skips the long benchmark loop).
[ -z "${BUILD_ONLY:-}" ] || exit 0
STDLIB="$(dirname "$(dirname "$(readlink -f "$(command -v "$KOTLINC")")")")/lib/kotlin-stdlib.jar"
: > "$OUT/results.csv"
for cand in a b c d; do
    java -cp "$OUT/classes-$cand:$JNA_JAR:$STDLIB" -Djna.library.path="$OUT/lib-$cand" \
        spike.harness.MainKt "$cand" >> "$OUT/results.csv"
done
echo "results (label,op,median_ns,p99_ns): $OUT/results.csv"
echo "build times: $OUT/build-times.csv; sizes (cand,kt lines,kt bytes,class bytes): $OUT/sizes.csv"
