#!/usr/bin/env bash
# Runs a command against one of the shared AVDs: takes the lock of the AVD, boots it, runs the
# command with ANDROID_SERIAL set, stops the emulator by pid and frees the lock.
# Called by `just with-emulator`; see "Shared emulators for agents" in CONTRIBUTING.md.
set -uo pipefail

name="${1:?usage: with-emulator.sh <avd> <command...>}"
shift
[ $# -gt 0 ] || { echo "No command to run against $name." >&2; exit 2; }
# One port per AVD, so two agents never pick the same serial.
case "$name" in
    gatuno-phone-1) port=5560 ;;
    gatuno-phone-2) port=5562 ;;
    gatuno-tablet-1) port=5564 ;;
    gatuno-tablet-2) port=5566 ;;
    *) echo "Unknown AVD '$name': use gatuno-phone-1, gatuno-phone-2, gatuno-tablet-1 or gatuno-tablet-2." >&2; exit 2 ;;
esac
: "${EMULATOR_SDK_ROOT:?run inside nix develop .#ci-native-emulator}"
serial="emulator-$port"
log="/tmp/$name.log"
[ -w /dev/kvm ] || { echo "/dev/kvm is missing or not writable." >&2; exit 1; }

exec 9> "/tmp/gatuno-emulator-$name.lock"
flock -n 9 || { echo "$name is in use: pick another AVD or wait." >&2; exit 1; }
# From here on every child closes fd 9. The adb server outlives this script, and a child that
# inherited the descriptor would keep the lock after it.
devices="$(adb devices 9>&-)"
if [ "$(grep -c '^emulator-' <<< "$devices")" -ge 2 ]; then
    echo "Two emulators already run on this machine: wait for one to stop." >&2
    exit 1
fi
if grep -q "^$serial[[:space:]]" <<< "$devices"; then
    echo "$serial is attached to adb already, but nobody holds the lock of $name: a run that crashed left it. Stop it by the pid in /tmp/$name.pid if it is yours." >&2
    exit 1
fi

pid=''
stop() {
    [ -n "$pid" ] || return 0
    adb -s "$serial" emu kill > /dev/null 2>&1 9>&-
    for _ in $(seq 30); do
        kill -0 "$pid" 2> /dev/null || break
        sleep 1 9>&-
    done
    # Only kill the pid if it is still the emulator, not a reused pid.
    if kill -0 "$pid" 2> /dev/null && grep -qa qemu "/proc/$pid/cmdline"; then kill "$pid"; fi
    wait "$pid" 2> /dev/null
    pid=''
    rm -f "/tmp/$name.pid"
    echo "Stopped $serial"
}
trap stop EXIT
trap 'exit 130' INT TERM

# The emulator SDK is set for the emulator alone: it has neither the NDK nor the platform the
# app compiles against, so the command keeps the ANDROID_HOME of the shell.
ANDROID_HOME="$EMULATOR_SDK_ROOT" ANDROID_SDK_ROOT="$EMULATOR_SDK_ROOT" \
    ANDROID_AVD_HOME="${ANDROID_AVD_HOME:-$HOME/.android/avd}" \
    setsid "$EMULATOR_SDK_ROOT/emulator/emulator" -avd "$name" -port "$port" -no-window -no-audio \
    -gpu swiftshader_indirect -no-snapshot-save > "$log" 2>&1 < /dev/null 9>&- &
pid=$!
echo "$pid" > "/tmp/$name.pid"
echo "Booting $name on $serial (log: $log)..."
start=$SECONDS
until [ "$(adb -s "$serial" shell getprop sys.boot_completed 2> /dev/null < /dev/null 9>&- | tr -d '\r')" = 1 ]; do
    kill -0 "$pid" 2> /dev/null || { echo "The emulator exited early; see $log" >&2; exit 1; }
    [ $((SECONDS - start)) -lt 600 ] || { echo "Timed out waiting for boot; see $log" >&2; exit 1; }
    sleep 2 9>&-
done
echo "Booted in $((SECONDS - start)) s"

ANDROID_SERIAL="$serial" "$@" 9>&-
