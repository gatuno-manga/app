# Common development tasks. Run `just` to list them.
# Enter the dev shell first: `nix develop` (or use direnv).

# Lets shebang recipes read their arguments as $1, $2 instead of interpolating them into the script.
set positional-arguments

default:
    @just --list

# Install git hooks and fetch dependencies
setup:
    lefthook install
    flutter pub get

# Run code generation (drift, freezed, etc.)
gen:
    dart run build_runner build --delete-conflicting-outputs

# Generate localization files
l10n:
    flutter gen-l10n

# Static analysis, including the gatuno_lints plugin rules.
# `dart analyze` is used instead of `flutter analyze` because the latter exits
# before analyzer plugins report, so plugin diagnostics would be dropped.
analyze:
    dart analyze

# Run unit and widget tests
test:
    flutter test

# Run tests with coverage (lcov at coverage/lcov.info)
coverage:
    flutter test --coverage

# Format Dart files (defaults to the whole project)
fmt *files='.':
    dart format {{ files }}

# Fail when lib/ or test/ Dart files are not formatted (CI runs the same command)
fmt-check:
    dart format --output=none --set-exit-if-changed lib test

# Unit tests of the gatuno_lints analyzer plugin (tool/gatuno_lints)
test-lints:
    cd tool/gatuno_lints && dart pub get && dart test

# Check the design context: the DTCG copy .impeccable/tokens.json and design/rules.json are current, `tools design check` passes (the committed Compose theme is what `tools design generate` writes, the token constraints hold), DESIGN.md and design.json agree, and the surface files name real tokens
design-tokens:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo run --locked -q -p gatuno-design-tokens -- .
    tmp="$(mktemp)"
    trap 'rm -f "$tmp"' EXIT
    tools design migrate .impeccable/design.json --out "$tmp" --force >/dev/null 2>&1
    cargo run --locked -q -p gatuno-design-tokens -- . --enrich "$tmp"
    if ! diff -q "$tmp" .impeccable/tokens.json >/dev/null; then
        echo ".impeccable/tokens.json is stale: run just design-tokens-gen and commit it." >&2
        exit 1
    fi
    tools design check

# Regenerate .impeccable/tokens.json, the Compose theme in :design-system and the catalogue of the design lints from .impeccable/design.json and tools.toml; commit the output
design-tokens-gen:
    tools design migrate .impeccable/design.json --out .impeccable/tokens.json --force >/dev/null 2>&1
    cargo run --locked -q -p gatuno-design-tokens -- . --enrich .impeccable/tokens.json
    tools design generate
    tools design rules --format json > design/rules.json

# Fail when `flutter gen-l10n` changes or adds files under lib/l10n (run `just l10n` and commit)
l10n-check:
    #!/usr/bin/env bash
    set -euo pipefail
    flutter gen-l10n
    if ! git diff --quiet -- lib/l10n || [ -n "$(git ls-files --others --exclude-standard lib/l10n)" ]; then
        echo "lib/l10n differs from the committed output: commit the regenerated files (just l10n)." >&2
        exit 1
    fi

# Flutter gate: format check, analysis, tests, lint-rule tests and l10n staleness
flutter-check: fmt-check analyze test test-lints l10n-check

# New stack gate: Rust, design tokens (the generated theme is current), licences of the About page, Kotlin lints and tests, android:process guard (needs the default or `ci-native` nix shell: cargo-ndk, NDK)
native-check: rust-check design-tokens licences-check kotlin-lint kotlin-typed-lint kotlin-test check-android-process feature-sample-check

# Full local gate: both stacks
check: flutter-check native-check

# Apply automated Dart fixes (defaults to the whole project)
# `dart fix` accepts a single path, so run it once per argument.
fix *files='.':
    #!/usr/bin/env bash
    set -euo pipefail
    for f in {{ files }}; do
        dart fix --apply "$f"
    done

# Headless Android emulator (run inside `nix develop .#emulator`).
# The emulator tools come from a separate SDK ($EMULATOR_SDK_ROOT) that holds the
# emulator and one system image; Flutter and Gradle keep using the default SDK.
# The Nix store is read-only, so the AVD lives in $ANDROID_AVD_HOME (default ~/.android/avd).

emulator_lock := '/tmp/gatuno-emulator.lock'
emulator_log := '/tmp/gatuno-emulator.log'
emulator_serial := 'emulator-5554'

# Create the AVD for a profile once; AVD_RAM (MB) and AVD_CORES override the size.
# phone: `gatuno`, 1170x2532 px at 480 dpi = 390x844 dp (Figma mobile frames).
# tablet: `gatuno-tablet`, 1668x2388 px at 320 dpi = 834x1194 dp (1194x834 rotated; Figma tablet frames).
avd $profile='phone':
    #!/usr/bin/env bash
    set -euo pipefail
    case "$profile" in
        phone) name=gatuno; width=1170; height=2532; density=480 ;;
        tablet) name=gatuno-tablet; width=1668; height=2388; density=320 ;;
        *) echo "Unknown profile '$profile': use phone or tablet." >&2; exit 1 ;;
    esac
    : "${EMULATOR_SDK_ROOT:?run inside nix develop .#emulator}"
    export ANDROID_HOME="$EMULATOR_SDK_ROOT" ANDROID_SDK_ROOT="$EMULATOR_SDK_ROOT"
    : "${EMULATOR_SYSTEM_IMAGE:?run inside nix develop .#emulator}"
    # Exported so avdmanager and the emulator use the directory edited below.
    export ANDROID_AVD_HOME="${ANDROID_AVD_HOME:-$HOME/.android/avd}"
    avd_home="$ANDROID_AVD_HOME"
    mkdir -p "$avd_home"
    if [ ! -d "$avd_home/$name.avd" ]; then
        # PATH has the default SDK's avdmanager, which cannot see the image.
        avdmanager=("$EMULATOR_SDK_ROOT"/cmdline-tools/*/bin/avdmanager)
        echo no | "${avdmanager[0]}" create avd --name "$name" \
            --package "$EMULATOR_SYSTEM_IMAGE" --device pixel_6
    fi
    # Re-applied on every run so a changed AVD_RAM / AVD_CORES takes effect.
    config="$avd_home/$name.avd/config.ini"
    set_key() {
        if grep -q "^$1=" "$config"; then sed -i "s|^$1=.*|$1=$2|" "$config"; else echo "$1=$2" >> "$config"; fi
    }
    set_key hw.ramSize "${AVD_RAM:-4096}"
    set_key hw.cpu.ncore "${AVD_CORES:-4}"
    set_key hw.lcd.width "$width"
    set_key hw.lcd.height "$height"
    set_key hw.lcd.density "$density"
    echo "AVD $name ready in $avd_home"

# Boot a profile's AVD headless (no lock screen) and wait until Android finished booting; only one emulator runs at a time
emulator $profile='phone':
    #!/usr/bin/env bash
    set -euo pipefail
    case "$profile" in
        phone) name=gatuno ;;
        tablet) name=gatuno-tablet ;;
        *) echo "Unknown profile '$profile': use phone or tablet." >&2; exit 1 ;;
    esac
    : "${EMULATOR_SDK_ROOT:?run inside nix develop .#emulator}"
    lock="{{ emulator_lock }}"
    serial="{{ emulator_serial }}"
    # A lock whose pid is gone, or was reused by another program, is stale.
    if [ -f "$lock" ]; then
        pid="$(cat "$lock")"
        if kill -0 "$pid" 2>/dev/null && grep -qa qemu "/proc/$pid/cmdline" 2>/dev/null; then
            echo "An emulator is already running (pid $pid). Run 'just emulator-stop' first." >&2
            exit 1
        fi
        rm -f "$lock"
    fi
    if adb devices | grep -q '^emulator-'; then
        echo "Another emulator is attached to adb. Stop it first." >&2
        exit 1
    fi
    export ANDROID_HOME="$EMULATOR_SDK_ROOT" ANDROID_SDK_ROOT="$EMULATOR_SDK_ROOT"
    export ANDROID_AVD_HOME="${ANDROID_AVD_HOME:-$HOME/.android/avd}"
    log="{{ emulator_log }}"
    # noclobber makes the lock atomic: of two simultaneous runs, one loses here.
    if ! (set -o noclobber; : > "$lock") 2>/dev/null; then
        echo "Another 'just emulator' is starting. Try again in a moment." >&2
        exit 1
    fi
    # -port pins the adb serial, so a phone on USB is never confused with it.
    # EMULATOR_FLAGS: more flags, split on spaces (tool/boot-emulator.sh gives -wipe-data).
    setsid "$EMULATOR_SDK_ROOT/emulator/emulator" -avd "$name" -port 5554 -no-window \
        -gpu swiftshader_indirect -no-audio -no-snapshot-save ${EMULATOR_FLAGS:-} > "$log" 2>&1 < /dev/null &
    echo $! > "$lock"
    echo "Booting $name (log: $log)..."
    for _ in $(seq 1 300); do
        if ! kill -0 "$(cat "$lock")" 2>/dev/null; then
            echo "The emulator exited early (did you run 'just avd $profile'?); see $log" >&2
            rm -f "$lock"
            exit 1
        fi
        if [ "$(adb -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; then
            # Drop leftover `wm size` / `wm density` overrides, so the screen is the AVD's own.
            adb -s "$serial" shell wm size reset > /dev/null 2>&1 || true
            adb -s "$serial" shell wm density reset > /dev/null 2>&1 || true
            # No lock screen: disable it, keep the screen on, then wait for the keyguard to go.
            adb -s "$serial" shell locksettings set-disabled true > /dev/null 2>&1 || true
            adb -s "$serial" shell svc power stayon true > /dev/null 2>&1 || true
            for _ in $(seq 1 15); do
                adb -s "$serial" shell input keyevent KEYCODE_WAKEUP > /dev/null 2>&1 || true
                adb -s "$serial" shell wm dismiss-keyguard > /dev/null 2>&1 || true
                # Captured first: `grep -q` closing the pipe early would fail it under pipefail.
                windows="$(adb -s "$serial" shell dumpsys window 2>/dev/null || true)"
                grep -q 'isKeyguardShowing=true' <<< "$windows" || break
                sleep 1
            done
            if grep -q 'isKeyguardShowing=true' <<< "$windows"; then
                echo "Warning: the lock screen is still showing." >&2
            fi
            echo "Emulator ready ($name, $serial)"
            exit 0
        fi
        sleep 2
    done
    echo "Timed out waiting for boot; see $log" >&2
    exit 1

# Boot a shared AVD (gatuno-phone-1, gatuno-phone-2, gatuno-tablet-1, gatuno-tablet-2), run a command against it, stop it
with-emulator avd +command:
    @tool/with-emulator.sh "$@"

# Rotate the running emulator: portrait, landscape (e.g. the 1194x834 dp tablet frames), or no argument to toggle
emulator-rotate $orientation='toggle':
    #!/usr/bin/env bash
    set -euo pipefail
    serial="{{ emulator_serial }}"
    adb -s "$serial" get-state > /dev/null 2>&1 || { echo "No emulator on $serial; run 'just emulator' first." >&2; exit 1; }
    current="$(adb -s "$serial" shell settings get system user_rotation | tr -d '\r')"
    case "$orientation" in
        portrait) rotation=0 ;;
        landscape) rotation=1 ;;
        toggle) if [ "$current" = 0 ] || [ "$current" = null ]; then rotation=1; else rotation=0; fi ;;
        *) echo "Unknown orientation '$orientation': use portrait, landscape or no argument." >&2; exit 1 ;;
    esac
    # Auto-rotate off, so the chosen rotation sticks.
    adb -s "$serial" shell settings put system accelerometer_rotation 0
    adb -s "$serial" shell settings put system user_rotation "$rotation"
    if [ "$rotation" = 0 ]; then echo "Rotated to portrait"; else echo "Rotated to landscape"; fi

# Shut the emulator down and release the lock
emulator-stop:
    #!/usr/bin/env bash
    set -euo pipefail
    lock="{{ emulator_lock }}"
    adb -s "{{ emulator_serial }}" emu kill > /dev/null 2>&1 || true
    if [ -f "$lock" ]; then
        pid="$(cat "$lock")"
        for _ in $(seq 1 15); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
        # Only kill the pid if it is still the emulator, not a reused pid.
        if kill -0 "$pid" 2>/dev/null && grep -qa qemu "/proc/$pid/cmdline" 2>/dev/null; then
            kill "$pid"
        fi
        rm -f "$lock"
    fi
    # adb forgets the device a moment after the process exits; wait so a following `just emulator` is not refused.
    for _ in $(seq 1 15); do
        devices="$(adb devices)"
        grep -q '^emulator-' <<< "$devices" || break
        sleep 1
    done
    echo "Emulator stopped"

# Save a PNG of the running emulator to screenshots/<name>.png (git-ignored)
screenshot name:
    #!/usr/bin/env bash
    set -euo pipefail
    name="$1"
    case "$name" in
        */* | '' | .*) echo "Use a plain name without '/' or a leading dot." >&2; exit 1 ;;
    esac
    mkdir -p screenshots
    tmp="$(mktemp screenshots/.tmp.XXXXXX)"
    trap 'rm -f "$tmp"' EXIT
    adb -s "{{ emulator_serial }}" exec-out screencap -p > "$tmp"
    mv "$tmp" "screenshots/$name.png"
    echo "screenshots/$name.png"

# Verify repo settings, labels and milestones against tools.toml (needs a token that can read merge settings), and the pinned actions of the workflows ([actions])
repo-check:
    tools repo check
    tools actions check

# Fail when an action of the workflows is behind its latest major (tool/actions-latest.toml)
actions-latest:
    tools actions check --config tool/actions-latest.toml --workflows .github/workflows --workflows .github/actions

# Rust workspace (crates/). Run inside `nix develop` or `nix develop .#ci-native`.
# The `rust-` prefix keeps these apart from the Flutter recipes above.

# Format the Rust workspace
rust-fmt:
    cargo fmt --all

# Fail when Rust files are not formatted
rust-fmt-check:
    cargo fmt --all --check

# Run clippy on every target; warnings are errors
rust-clippy:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

# Run the crates of the app against a real api in containers of its own (docker; see "The contract
# with the api" in CONTRIBUTING.md): `just contract-test [api tag]`. `just contract-record` writes
# the answers the fixtures start from instead
contract-test *ref:
    tool/contract/run.sh {{ref}}

contract-record *ref:
    tool/contract/run.sh --record {{ref}}

# Run the Rust tests, then again with `test-roots` on for every workspace crate that declares
# that feature: no manifest enables it, so the TLS tests behind it need it on the command line (#562).
# The probes of `gatuno-ffi` (#587) are compiled only with `test-probes`, so their tests need it too
rust-test:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo test --locked --workspace
    echo "tests of gatuno-ffi with the test-probes feature"
    cargo test --locked -p gatuno-ffi --features test-probes
    crates=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json, sys; print("\n".join(p["name"] for p in json.load(sys.stdin)["packages"] if "test-roots" in p["features"]))')
    if [ -z "$crates" ]; then
        echo 'no workspace crate declares the test-roots feature; gatuno-http must' >&2
        exit 1
    fi
    for crate in $crates; do
        echo "tests of $crate with the test-roots feature"
        cargo test --locked -p "$crate" --features test-roots
    done

# Run every benchmark once, as a test: they compile and their operations succeed. No timing is
# read, so a slow machine cannot fail it (#648)
rust-bench-check:
    cargo test --locked --workspace --bench '*'

# Run the benchmarks with the release profile and print their timings; arguments go to divan
# (a name filter, `--sample-count 200`). Never part of a gate: see docs/reports/rust-core-size-and-benchmarks.md
rust-bench *args:
    cargo bench --locked --workspace --bench '*' -- {{args}}

# Check the architecture boundaries (arch-lint.toml and the crate manifests)
rust-arch:
    cargo run --locked -q -p gatuno-architecture -- .

# Regenerate arch-lint.toml from architecture.toml; run it after changing the table
rust-arch-gen:
    cargo run --locked -q -p gatuno-architecture -- . --write

# Rewrite the schema snapshot of the previous release; run it at each release tag
store-snapshot:
    cargo run --locked -q -p gatuno-store --features test-support --example snapshot -- crates/capabilities/store/snapshots/previous-release.sql

# Clippy for the Android target, which compiles the JNI entry that host clippy skips
rust-clippy-android:
    cargo ndk -t arm64-v8a clippy --locked -p gatuno-ffi --all-features -- -D warnings

# Fail when a Cargo manifest or .cargo/config sets panic=abort: the FFI boundary needs
# unwinding so a Rust panic reaches Kotlin as an exception (#347)
rust-check-unwind:
    #!/usr/bin/env bash
    set -uo pipefail
    # Test the output, not grep's status: grep exits 2 for a missing path (no .cargo/)
    # even when it matched.
    found=$(grep -rsnE 'panic *= *"abort"|panic=abort' --include=Cargo.toml --include='config*' Cargo.toml crates tools .cargo)
    if [ -n "$found" ]; then
        echo "$found" >&2
        echo 'panic=abort breaks the FFI panic boundary' >&2
        exit 1
    fi

# Fail when the release build of gatuno-ffi resolves a test-only feature in any crate, with its
# default features or with all of them: test-roots (#562), test-support (#591) or tokio's
# test-util. They enter only through [dev-dependencies] or the command line of a test run.
# Arguments go to `cargo tree`.
rust-feature-guard *args:
    tool/check-release-features.sh {{args}}

# Show the feature guard failing on a build with test-roots of gatuno-http and on the fixtures
# of tool/fixtures/release-features/ (feature unification, a [dependencies] entry, a forwarding
# feature of gatuno-ffi), and passing on the dev-dependencies-only control (#562)
rust-feature-guard-test:
    tool/test-release-features.sh

# Fail when Cargo.lock holds a second version of rustls-platform-verifier or of its Android
# half: the JNI init in gatuno-ffi sets up one, and a second copy would verify with a verifier
# nobody initialised (#369). Also fail when the dependencies of gatuno-http hold more than one
# rustls: it reads a refused certificate from the rustls error of reqwest by type, and with its
# own rustls in another version than reqwest's it would never find one (#659). The argument is
# for showing the check fail: `just rust-verifier-guard gatuno-testkit` (rumqttd brings a second)
rust-verifier-guard package="gatuno-http":
    #!/usr/bin/env bash
    set -euo pipefail
    for name in rustls-platform-verifier rustls-platform-verifier-android; do
        count=$(grep -c "^name = \"$name\"\$" Cargo.lock || true)
        if [ "$count" -ne 1 ]; then
            echo "Cargo.lock holds $count versions of $name, expected exactly 1" >&2
            exit 1
        fi
    done
    versions=$(cargo tree --locked -p {{package}} -e normal --target all --prefix none -f '{p}' | grep -c '^rustls v[^ ]*$' || true)
    if [ "$versions" -ne 1 ]; then
        echo "the dependencies of {{package}} hold $versions versions of rustls, expected exactly 1: pin rustls in Cargo.toml to the version reqwest builds" >&2
        exit 1
    fi

# Fail when the release build of gatuno-ffi would not get the LTO of [profile.release]: cargo
# skips it, with no warning, unless the unit is a cdylib alone, which the `--crate-type` of the
# Gradle task makes it. Compiles nothing: it reads the unit graph of that command (#648)
rust-profile-guard:
    tool/check-release-profile.sh

# The static half of the Rust gate: format check, clippy (host and Android), unwind guard, release profile guard, feature guard and its self-test, verifier guard and architecture boundaries. CI runs it beside `rust-check-test` as one job
rust-check-static: rust-fmt-check rust-clippy rust-clippy-android rust-check-unwind rust-profile-guard rust-feature-guard rust-feature-guard-test rust-verifier-guard rust-arch

# The test half of the Rust gate: the tests (with the test-probes and test-roots runs) and one run of each benchmark
rust-check-test: rust-test rust-bench-check

# Rust gate: format check, clippy (host and Android), tests, one run of each benchmark, unwind guard, release profile guard, feature guard and its self-test, verifier guard and architecture boundaries
rust-check: rust-check-static rust-check-test

# Generate the Kotlin bindings from the built ffi library into target/bindings/kotlin, with the
# crates/ffi/uniffi.toml that the `:core` Gradle task passes (package com.gatuno.core.ffi, newtypes
# as value classes), so the output is what the app compiles against.
# Linux host only (reads target/debug/libgatuno_ffi.so); the Android build generates its own
# bindings per variant through the `:core` Gradle tasks (`just native-build`).
rust-bindgen:
    cargo build --locked -p gatuno-ffi
    cargo run -q -p uniffi-bindgen -- generate --library target/debug/libgatuno_ffi.so --language kotlin --no-format --config crates/ffi/uniffi.toml --out-dir target/bindings/kotlin

# Fail when a manifest of android-native/ sets android:process (add --require-merged in CI)
check-android-process *args:
    tool/check-no-android-process.sh {{args}}

# Build the Rust core for arm64-v8a and x86_64 and package it (debug) into the :core library
native-build:
    cd android-native && ./gradlew :core:assembleDebug

# Build the release Rust library and bindings, then compile :testing and :feature-api against them (#695).
# Fails when the release bindings export a probe symbol or a main source set names a probe member;
# also proves the release profile links for both ABIs
native-release-bindings:
    cd android-native && ./gradlew :testing:compileReleaseKotlin :feature-api:compileReleaseKotlin

# Build the release APK of the native app (unsigned: the native app has no signing config yet).
# First the test that the optimised build still unwinds a panic out of the gate, which no gate
# runs because it needs a release build (#648)
native-release:
    cargo test --locked --release -p gatuno-ffi --lib gate::tests::a_panic_in_a_command_unwinds_out_of_the_gate
    cd android-native && ./gradlew :app:assembleRelease

# Print the bytes of the release APK and of every native library in it, beside the Rust library
# as cargo wrote it (unstripped); builds the release APK first. Fails when a file is missing, or
# when the Rust library in the APK is over its ceiling: see docs/reports/rust-core-size-and-benchmarks.md
native-size: native-release
    #!/usr/bin/env python3
    import pathlib
    import sys
    import zipfile

    # Bytes of libgatuno_ffi.so in the APK. A tripwire for a build that lost its LTO or its
    # opt-level (+15% and more), not a target: when a dependency or a feature takes the
    # library over it, check `just rust-profile-guard`, then raise it by what was added and
    # add the row to the report.
    CEILING = {"arm64-v8a": 5_150_000, "x86_64": 5_480_000}

    root = pathlib.Path("android-native")
    built = sorted((root / "core/build/rust/release/jniLibs").glob("*/libgatuno_ffi.so"))
    apks = sorted((root / "app/build/outputs/apk/release").glob("*.apk"))
    if not built or len(apks) != 1:
        sys.exit(f"expected the Rust library per ABI and one release APK, found {len(built)} and {len(apks)}")
    for library in built:
        print(f"{library.stat().st_size:>10}  as cargo wrote it  {library.parent.name}/{library.name}")
    apk = apks[0]
    print(f"{apk.stat().st_size:>10}  {apk.name}")
    packaged = {}
    with zipfile.ZipFile(apk) as archive:
        for entry in archive.infolist():
            if entry.filename.startswith("lib/"):
                kept = "stored" if entry.compress_type == zipfile.ZIP_STORED else f"deflated to {entry.compress_size}"
                print(f"{entry.file_size:>10}  in the APK, {kept}  {entry.filename}")
                if entry.filename.endswith("/libgatuno_ffi.so"):
                    packaged[entry.filename.split("/")[1]] = entry.file_size
    missing = sorted(set(CEILING) - set(packaged))
    if missing:
        sys.exit(f"the APK has no libgatuno_ffi.so for {', '.join(missing)}")
    over = [f"{abi}: {size} > {CEILING[abi]}" for abi, size in sorted(packaged.items()) if size > CEILING.get(abi, 0)]
    if over:
        sys.exit("libgatuno_ffi.so is over its ceiling (" + "; ".join(over) + "): see CEILING in the native-size recipe")

# Instrumented tests of every module under android-native/ on the device adb sees (a running
# emulator: `just avd` then `just emulator`, inside `nix develop .#ci-native-emulator` or `.#emulator`).
# Runs the suite once and fails when a test fails; it neither boots nor stops the emulator.
# Before it builds, it fails within minutes when the device has no validated Wi-Fi or no mobile data (tool/await-networks.sh).
native-instrumented:
    #!/usr/bin/env bash
    set -euo pipefail
    if ! adb devices | grep -qE '^[^[:space:]]+[[:space:]]+device$'; then
        echo "No device attached to adb. Run 'just avd' and 'just emulator' first." >&2
        exit 1
    fi
    tool/await-networks.sh
    cd android-native && ./gradlew connectedDebugAndroidTest

# For `just native-instrumented-apks`. TASKS run in the same Gradle build.
# Build the debug APK and the test APK of every module with instrumented tests into android-native/build/test-apks
native-test-apks *tasks:
    #!/usr/bin/env bash
    set -euo pipefail
    cd android-native
    out=build/test-apks
    modules="$(find . -path '*/src/androidTest' -not -path '*/build/*' | sed 's|^\./||; s|/src/androidTest$||' | sort)"
    ./gradlew :app:assembleDebug $(sed 's|/|:|g; s|.*|:&:assembleDebugAndroidTest|' <<< "$modules") {{ tasks }}
    rm -rf "$out"
    mkdir -p "$out"
    # cp fails when a module has no APK or, by the target name, more than one.
    cp app/build/outputs/apk/debug/*.apk "$out/app.apk"
    for module in $modules; do
        cp "$module"/build/outputs/apk/androidTest/debug/*.apk "$out/${module//\//-}-androidTest.apk"
    done
    ls -l "$out"

# CI runs the two parts on an emulator each; `just native-instrumented` builds and runs everything.
# Run the instrumented tests of the APKs in DIR without Gradle (PART: all, held or rest, see tool/run-test-apks.py)
native-instrumented-apks dir='android-native/build/test-apks' part='all':
    tool/run-test-apks.py "{{ dir }}" "{{ part }}"

# detekt and ktlint on android-native/ (cosmo limits, #331 decision 5), plus the tests
# of the custom detekt rules in android-native/detekt-rules. Any finding fails.
kotlin-lint:
    tool/check-words.py --self-test
    tool/check-words.py
    cd android-native && ./gradlew kotlinLint :detekt-rules:test

# Fix the Kotlin formatting ktlint reports
kotlin-fmt:
    cd android-native && ./gradlew ktlintFormat

# detekt only (no ktlint), for the pre-commit hook
kotlin-detekt:
    cd android-native && ./gradlew detekt

# The Compose design lints of jaoppb/tools (design/rules.json) and the detekt rules that resolve types
# (config/detekt/typed.yml). It compiles what the modules depend on, the Rust core included
kotlin-typed-lint:
    cd android-native && ./gradlew typedLint

# Gradle unit tests of the app modules (feature contract tests, registry tests); also builds the Rust core
kotlin-test:
    cd android-native && ./gradlew testDebugUnitTest

# Regenerate android-native/gradle/verification-metadata.xml (Gradle dependency verification, #734) and show the diff to review.
# Starts from an empty Gradle home and without the CI mirror, so the checksums come from Maven Central and
# Google, not from what an earlier build left in ~/.gradle; runs every task CI resolves (needs the default
# or `ci-native` nix shell: the build compiles the Rust core). Reuses no old entries: a removed
# dependency leaves the file too. Robolectric's own downloads (~/.m2) are outside Gradle and not covered.
gradle-verification-update:
    #!/usr/bin/env bash
    set -euo pipefail
    home=$(mktemp -d)
    trap 'rm -rf "$home"' EXIT
    unset GATUNO_MAVEN_MIRROR
    file=android-native/gradle/verification-metadata.xml
    rm -f "$file"
    cd android-native
    export GRADLE_USER_HOME="$home"
    ./gradlew --no-daemon --no-build-cache --no-configuration-cache --write-verification-metadata sha256 \
        :app:assembleDebug :app:assembleDebugAndroidTest :device-tests:assembleDebugAndroidTest \
        testDebugUnitTest kotlinLint typedLint :detekt-rules:test \
        :testing:compileReleaseKotlin :feature-api:compileReleaseKotlin \
        :app:assembleRelease :app:processReleaseManifest :app:releaseDependencies
    cd ..
    git --no-pager diff --stat -- "$file"
    echo "Review the diff: every new or changed checksum must belong to a dependency you meant to update."

# Fail when the open-source licences of the About page are not those of the release build, or when a
# dependency has no known licence (#894). Resolves the metadata of the dependencies; compiles no app code
licences-check: release-dependencies
    tool/licences.py --check

# Rewrite the open-source licences of the About page; run it after changing a dependency and commit the result
licences-gen: release-dependencies
    tool/licences.py

[private]
release-dependencies:
    cd android-native && ./gradlew :app:releaseDependencies

# Add a throwaway Kotlin feature module in a temp copy and check it is discovered with no shared-file edit
feature-sample-check:
    tool/check-feature-discovery.sh
