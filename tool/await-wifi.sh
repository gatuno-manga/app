#!/usr/bin/env bash
# Waits until every device the instrumented tests will run on uses a validated, unmetered Wi-Fi,
# which the download tests of :device-tests need (DeviceNetwork.kt asks the same). The Wi-Fi of the
# emulator sometimes hangs as it connects; it is switched off and on once, and then this fails.
# Without it each of those tests waits on its own and the run fails after most of an hour (#898).
# Called by `just native-instrumented`, which CI runs too.
set -uo pipefail

first_wait=30
second_wait=60

if [ -n "${ANDROID_SERIAL:-}" ]; then
    serials="$ANDROID_SERIAL"
else
    serials="$(adb devices | awk '$2 == "device" { print $1 }')"
fi
[ -n "$serials" ] || { echo "No device attached to adb." >&2; exit 1; }

# adb reads stdin unless told not to, and a sick emulator can leave it hanging.
on_device() { timeout 20 adb -s "$serial" shell "$@" < /dev/null 2>&1 | tr -d '\r'; }

# One line per network: its id, "(default)" for the one apps get, then its transport and capabilities.
networks() {
    on_device dumpsys connectivity | awk '
        /^Active default network:/ { active = $4 }
        /^ *NetworkAgentInfo[{]/ && match($0, /network[{][0-9]+[}]/) {
            id = substr($0, RSTART + 8, RLENGTH - 9)
            if (match($0, /nc[{][[] Transports: [^ ]+ Capabilities: [^ ]+/))
                print id (id == active ? " (default) " : " ") substr($0, RSTART + 5, RLENGTH - 5)
        }'
}

has_wifi() {
    grep -E '^[0-9]+ \(default\) Transports: WIFI ' <<< "$1" | grep -E '[ &]VALIDATED(&|$)' | grep -qE '[ &]NOT_METERED(&|$)'
}

await_wifi() {
    local end=$((SECONDS + $1))
    while :; do
        found="$(networks)"
        has_wifi "$found" && return 0
        [ "$SECONDS" -lt "$end" ] || return 1
        sleep 2
    done
}

for serial in $serials; do
    start=$SECONDS
    if ! await_wifi "$first_wait"; then
        echo "$serial has no validated Wi-Fi after $first_wait s: switching it off and on once."
        on_device svc wifi disable
        sleep 2
        on_device svc wifi enable
        if ! await_wifi "$second_wait"; then
            {
                [ -z "${GITHUB_ACTIONS:-}" ] || echo "::error::The emulator has no validated Wi-Fi: no test ran."
                echo "$serial has no validated, unmetered Wi-Fi as its default network after $((SECONDS - start)) s,"
                echo "also after switching the Wi-Fi off and on. The download tests need it, so no test ran."
                echo "Networks found:"
                echo "${found:-none}" | sed 's/^/  /'
                echo "Wi-Fi status:"
                on_device cmd wifi status | cut -c1-200 | head -n 5 | sed 's/^/  /'
                echo "Restart the emulator (in CI: re-run the job)."
            } >&2
            exit 1
        fi
    fi
    echo "$serial has a validated Wi-Fi ($((SECONDS - start)) s)."
done
