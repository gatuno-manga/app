#!/usr/bin/env python3
"""Runs the instrumented tests of built APKs on the device adb sees, with no Gradle and no Rust.

usage: run-test-apks.py <directory of `just native-test-apks`> [all|held|rest]

`held` is the slowest class of :device-tests, SPLIT_CLASS, and `rest` is every other test: CI runs
them on two emulators (docs/reports/ci-latency.md). `rest` leaves out only what `held` runs, so a
new test or class is in it without a line here, and `held` fails when the class is gone.

`am instrument` exits 0 whatever happens, so this reads its report: a module passes only when each
of the tests it announced ended, none failed, and the run closed normally. Runs once, no retry.
"""

import re
import subprocess
import sys
import time
from pathlib import Path

APP = "app"
DEVICE_TESTS = "device-tests"
SPLIT_CLASS = "com.gatuno.devicetests.DownloadsHeldTest"
SKIPPED = {-3: "ignored", -4: "assumption not met"}


def adb(*args):
    done = subprocess.run(["adb", *args], stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace")
    if done.returncode != 0:
        sys.exit(f"adb {' '.join(args)} failed: {done.stdout}{done.stderr}")
    return done.stdout.replace("\r", "")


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
        for package in packages() - packages_before:
            adb("uninstall", package)
    for problem in failed:
        print(f"\nFAILED {problem}")
    sys.exit(f"\n{len(failed)} problem(s) in the instrumented tests" if failed else 0)


if __name__ == "__main__":
    main()
