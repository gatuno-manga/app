#!/usr/bin/env bash
# ART pass for ADR 0002, run after run-host.sh (it reuses that run's compiled harness classes).
#   nix develop --command docs/decisions/0002/run-emulator.sh [out-dir]
# Needs: an x86_64 emulator reachable by adb, KOTLINC (to locate kotlin-stdlib), and JNA_AAR_DIR, the
# unzipped net.java.dev.jna:jna:5.19.1 aar (classes.jar plus jni/x86_64/libjnidispatch.so).
set -euo pipefail
cd "$(dirname "$0")"
OUT="${1:-/tmp/newtype-spike-out}"
KOTLINC="${KOTLINC:?set KOTLINC}"
JNA_AAR_DIR="${JNA_AAR_DIR:?set JNA_AAR_DIR}"
STDLIB="$(dirname "$(dirname "$(readlink -f "$(command -v "$KOTLINC")")")")/lib/kotlin-stdlib.jar"
BT="$(ls -d "$ANDROID_HOME"/build-tools/* | tail -1)"
PLATFORM="$(ls -d "$ANDROID_HOME"/platforms/android-* | tail -1)/android.jar"
NDK="$(ls -d "$ANDROID_HOME"/ndk/* | tail -1)"
CLANG="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android34-clang"
export CARGO_TARGET_DIR="$OUT/target"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$CLANG" cc_x86_64_linux_android="$CLANG"
: > "$OUT/results-art.csv"
for cand in a b c d; do
    case "$cand" in a|b) feature=nt;; c) feature=rec;; d) feature=raw;; esac
    touch src/lib.rs
    cargo build --release --locked --lib --features "$feature" --target x86_64-linux-android
    rm -rf "$OUT/dex-$cand" && mkdir -p "$OUT/dex-$cand"
    jar cf "$OUT/classes-$cand.jar" -C "$OUT/classes-$cand" .
    "$BT/d8" --release --min-api 34 --lib "$PLATFORM" --output "$OUT/dex-$cand" \
        "$OUT/classes-$cand.jar" "$JNA_AAR_DIR/classes.jar" "$STDLIB"
    dir="/data/local/tmp/newtype-spike-$cand"
    adb shell "rm -rf $dir && mkdir -p $dir"
    adb push -q "$OUT/dex-$cand/classes.dex" "$JNA_AAR_DIR/jni/x86_64/libjnidispatch.so" \
        "$CARGO_TARGET_DIR/x86_64-linux-android/release/libnewtype_spike.so" "$dir/"
    adb shell "cd $dir && LD_LIBRARY_PATH=$dir app_process -Djava.class.path=$dir/classes.dex $dir spike.harness.MainKt $cand" \
        >> "$OUT/results-art.csv"
    adb shell "rm -rf $dir"
done
echo "results (label,op,median_ns,p99_ns): $OUT/results-art.csv"
