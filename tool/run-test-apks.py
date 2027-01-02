#!/usr/bin/env python3
"""Runs the instrumented tests of built APKs on the device adb sees, with no Gradle and no Rust.

usage: run-test-apks.py <directory of `just native-test-apks`> [all|held|rest]

`held` is the slowest class of :device-tests, SPLIT_CLASS, and `rest` is every other test: CI runs
them on two emulators (docs/reports/ci-latency.md). `rest` leaves out only what `held` runs, so a
new test or class is in it without a line here, and `held` fails when the class is gone.

`am instrument` exits 0 whatever happens, so this reads its report: a module passes only when each
of the tests it announced ended, none failed, and the run closed normally. Each test runs once, no
retry; an `adb uninstall` that fails is tried again, and an emulator that went away ends the script.
"""

import re
import subprocess
import sys
import threading
import time
from pathlib import Path

APP = "app"
DEVICE_TESTS = "device-tests"
SPLIT_CLASS = "com.gatuno.devicetests.DownloadsHeldTest"
SKIPPED = {-3: "ignored", -4: "assumption not met"}
UNINSTALL_TRIES = 3
# The longest command is an install; an adb that takes longer hangs.
ADB_SECONDS = 300
# How often a run of tests is checked for its device, and how long an answer may take.
LOOK_SECONDS = 30
ANSWER_SECONDS = 60
PAUSE_SECONDS = 5


def try_adb(*args, seconds=ADB_SECONDS):
    """Whether the command worked, then what it printed: on failure with the reason, never empty."""
    try:
        done = subprocess.run(
            ["adb", *args], stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace", timeout=seconds
        )
    except subprocess.TimeoutExpired:
        return False, f"no answer in {seconds} s"
    if done.returncode != 0:
        printed = f"{done.stdout}{done.stderr}".strip() or "adb printed nothing"
        return False, f"exit code {done.returncode}: {printed}"
    return True, done.stdout.replace("\r", "")


def require_device():
    """Ends the script when the device does not answer twice in a row: nothing else can run on it."""
    for again in (True, False):
        answered, reason = try_adb("shell", "true", seconds=ANSWER_SECONDS)
        if answered:
            return
        if again:
            time.sleep(PAUSE_SECONDS)
    sys.exit(f"::error::The emulator went away ({reason}): no more tests run.")


def adb(*args):
    worked, printed = try_adb(*args)
    if not worked:
        require_device()
        sys.exit(f"adb {' '.join(args)} failed, {printed}")
    return printed


def uninstall(package):
    for attempt in range(1, UNINSTALL_TRIES + 1):
        forced = attempt == 1 and not globals().get("FORCED")  # TEMPORARY (#1007)
        globals()["FORCED"] = True
        worked, reason = try_adb("uninstall", package + ".forced" if forced else package)
        if worked:
            return
        print(f"::warning::adb uninstall {package}, try {attempt} of {UNINSTALL_TRIES}, failed, {reason}", flush=True)
        require_device()
        # It can be gone and only the answer lost.
        if package not in packages():
            return
        time.sleep(PAUSE_SECONDS)
    sys.exit(f"adb uninstall {package} failed {UNINSTALL_TRIES} times, the last with {reason}")


def packages():
    return set(re.findall(r"^package:(\S+)", adb("shell", "pm", "list", "packages", "-3"), re.M))


def instrumentations():
    return set(re.findall(r"^instrumentation:(\S+)", adb("shell", "pm", "list", "instrumentation"), re.M))


def run(module, component, arguments):
    """Prints a line per test and returns what went wrong, one text per problem."""
    command = ["adb", "shell", "am", "instrument", "-w", "-r", *arguments, component]
    process = subprocess.Popen(
        command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace"
    )
    finished = threading.Event()

    def watch():
        # `am instrument` can wait for ever on a device that stopped answering.
        while not finished.wait(LOOK_SECONDS):
            try:
                require_device()
            except SystemExit:
                process.kill()
                return

    threading.Thread(target=watch, daemon=True).start()
    problems, status, key = [], {}, None
    announced, ended, closed, started = 0, 0, False, time.monotonic()
    rest = []
    for line in process.stdout:
        line = line.rstrip("\r\n")
        if match := re.match(r"INSTRUMENTATION_STATUS: (\w+)=(.*)", line):
            key = match[1]
            status[key] = match[2]
        elif match := re.match(r"INSTRUMENTATION_STATUS_CODE: (-?\d+)", line):
            code, name = int(match[1]), f"{status.get('class')}.{status.get('test')}"
            announced = int(status.get("numtests", announced))
            if code == 1:
                started = time.monotonic()
            else:
                ended += 1
                result = "ok" if code == 0 else SKIPPED.get(code, "FAILED")
                print(f"  {time.monotonic() - started:6.1f} s  {result}  {name}", flush=True)
                if "notClass" in command and "devicetests" in name:  # TEMPORARY (#1007): the emulator goes away
                    subprocess.run("kill -9 $(cat /tmp/gatuno-emulator.lock)", shell=True)
                if result == "FAILED":
                    problems.append(f"{name}\n{status.get('stack', '(no stack)')}")
            status, key = {}, None
        elif line.startswith("INSTRUMENTATION_CODE:"):
            closed, key = line.split(":")[1].strip() == "-1", None
        elif key and not line.startswith("INSTRUMENTATION_"):
            status[key] += "\n" + line  # A stack goes on over many lines.
        else:
            key = None
            rest.append(line)
    process.wait()
    finished.set()
    # A crash of the process ends the run with fewer tests, and a wrong filter with none.
    if not closed or announced == 0 or ended != announced:
        problems.append(f"{ended} of {announced} tests ended and the run did not close well:\n" + "\n".join(rest))
    print(f"{module}: {ended} tests", flush=True)
    return problems


def main():
    if len(sys.argv) not in (2, 3) or (part := (sys.argv + ["all"])[2]) not in ("all", "held", "rest"):
        sys.exit(__doc__)
    directory = Path(sys.argv[1])
    tests = {path.name.removesuffix("-androidTest.apk"): path for path in directory.glob("*-androidTest.apk")}
    if DEVICE_TESTS not in tests or not (directory / f"{APP}.apk").is_file():
        sys.exit(f"{directory} lacks the APKs of `just native-test-apks`")
    # Last, as in Gradle: they press Home and open the shade.
    modules = [DEVICE_TESTS] if part == "held" else sorted(tests, key=lambda name: (name == DEVICE_TESTS, name))
    failed = []
    try:
        for module in modules:
            print(f"== {module}", flush=True)
            packages_before, instrumentations_before = packages(), instrumentations()
            if module in (APP, DEVICE_TESTS):
                adb("install", "-r", "-t", str(directory / f"{APP}.apk"))
            adb("install", "-r", "-t", str(tests[module]))
            added = instrumentations() - instrumentations_before
            if len(added) != 1:
                sys.exit(f"{tests[module]} added {sorted(added)}, expected one instrumentation; uninstall what is left of it")
            filters = {"all": [], "held": ["-e", "class", SPLIT_CLASS], "rest": ["-e", "notClass", SPLIT_CLASS]}[part]
            for problem in run(module, added.pop(), filters if module == DEVICE_TESTS else []):
                failed.append(f"{module}: {problem}")
            require_device()
            for package in packages() - packages_before:
                uninstall(package)
    finally:
        for problem in failed:
            print(f"\nFAILED {problem}", flush=True)
    sys.exit(f"\n{len(failed)} problem(s) in the instrumented tests" if failed else 0)


if __name__ == "__main__":
    main()
