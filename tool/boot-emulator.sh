#!/usr/bin/env bash
# Boots the emulator of `just emulator` and waits for its networks (tool/await-networks.sh). An
# emulator that does not get them is stopped and booted again with its data wiped, as a fresh one,
# at most BOOTS times in all (#1007).
# The emulator jobs of CI call it; it stops the emulator of `just emulator`, and no other.
set -uo pipefail

boots=3
lock=/tmp/gatuno-emulator.lock

for boot in $(seq "$boots"); do
    # Past the 600 s that `just emulator` itself waits: only a hung adb reaches it.
    if timeout 660 just emulator && tool/await-networks.sh; then
        [ "$boot" -eq 1 ] || echo "The emulator is ready after $boot boots."
        exit 0
    fi
    [ "$boot" -lt "$boots" ] || break
    echo "::warning::Boot $boot of $boots gave no emulator with its networks: stopping it and booting again."
    pid="$(cat "$lock" 2> /dev/null)"
    timeout 120 just emulator-stop
    # One that ignored both requests of emulator-stop would make every later boot fail.
    if [ -n "$pid" ] && grep -qa qemu "/proc/$pid/cmdline" 2> /dev/null; then kill -9 "$pid"; fi
    rm -f "$lock"
    export EMULATOR_FLAGS=-wipe-data
done
echo "::error::No emulator with its networks after $boots boots: no test ran."
exit 1
