#!/usr/bin/env bash
# Waits until every device the instrumented tests will run on has the networks that the download
# tests of :device-tests switch between (DeviceNetwork.kt asks the same): a validated, unmetered
# Wi-Fi as the default network, and validated mobile data, which Android keeps up beside it. Each
# can be missing for the whole run after a bad boot, and is recovered once; then this fails.
# - The Wi-Fi of the emulator sometimes hangs as it connects (#898): it is switched off and on.
# - A Wi-Fi that came up at boot with no route to its DNS never validates, and the system does not
#   join it again by itself after it was switched off; nor when it was never saved. The network of
#   the emulator is joined by name, which only an emulator gets (#1007).
# - The phone app does not notice the carrier settings when BOOT_COMPLETED comes while they load
#   for the first time, and then never connects (#913). It reads them again after airplane mode;
#   `svc data disable` and `enable` change nothing.
# Without this each test that needs the network waits on its own and fails late in the run.
# Called by `just native-instrumented` and, in the emulator jobs of CI, by tool/boot-emulator.sh.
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

has_mobile_data() {
    grep -E '^[0-9]+ (\(default\) )?Transports: CELLULAR ' <<< "$1" | grep -qE '[ &]VALIDATED(&|$)'
}

has_both() { has_wifi "$1" && has_mobile_data "$1"; }

# await <check> <seconds>
await() {
    local end=$((SECONDS + $2))
    while :; do
        found="$(networks)"
        "$1" "$found" && return 0
        [ "$SECONDS" -lt "$end" ] || return 1
        sleep 2
    done
}

# fail <what is missing> <what was tried>
fail() {
    {
        [ -z "${GITHUB_ACTIONS:-}" ] || echo "::warning::The emulator has no $1."
        echo "$serial has no $1 after $((SECONDS - start)) s, also after $2."
        echo "The download tests need it, so no test ran."
        echo "Networks found:"
        echo "${found:-none}" | sed 's/^/  /'
        echo "Wi-Fi status:"
        on_device cmd wifi status | cut -c1-200 | head -n 5 | sed 's/^/  /'
        echo "SIM: $(on_device getprop gsm.sim.state), operator: $(on_device getprop gsm.operator.alpha)," \
            "mobile_data=$(on_device settings get global mobile_data)"
        echo "Restart the emulator (in CI, tool/boot-emulator.sh does, a limited number of times)."
    } >&2
    exit 1
}

for serial in $serials; do
    start=$SECONDS
    if ! await has_wifi "$first_wait"; then
        echo "$serial has no validated Wi-Fi after $first_wait s: switching it off and on once."
        on_device svc wifi disable
        sleep 2
        on_device svc wifi enable
        # Not on a phone: it would save a network there.
        if [[ "$serial" == emulator-* ]]; then
            sleep 2
            on_device cmd wifi connect-network AndroidWifi open > /dev/null
        fi
        await has_wifi "$second_wait" || fail "validated, unmetered Wi-Fi as its default network" "switching the Wi-Fi off and on and joining its network"
    fi
    if ! await has_mobile_data "$first_wait"; then
        echo "$serial has no validated mobile data after $first_wait s: switching airplane mode on and off once."
        on_device cmd connectivity airplane-mode enable
        sleep 3
        on_device cmd connectivity airplane-mode disable
        # Airplane mode took the Wi-Fi away too.
        await has_both "$second_wait" || fail "validated mobile data beside a validated Wi-Fi" "switching airplane mode off and on"
    fi
    echo "$serial has a validated Wi-Fi and mobile data ($((SECONDS - start)) s)."
done
