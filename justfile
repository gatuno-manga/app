# Common development tasks. Run `just` to list them.
# Enter the dev shell first: `nix develop` (or use direnv).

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

# Check design token consistency (DESIGN.md, .impeccable/design.json, theme)
design-tokens:
    python3 tool/check_design_tokens.py

# Full local gate: format check, analysis, tests, lint-rule tests and design tokens
check: fmt-check analyze test test-lints design-tokens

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
# The Nix store is read-only, so the AVD lives under ~/.android/avd.

avd_name := 'gatuno'
emulator_lock := '/tmp/gatuno-emulator.lock'

# Create the `gatuno` AVD once (390x844 dp like the Figma mobile frames); AVD_RAM (MB) and AVD_CORES override the size
avd:
    #!/usr/bin/env bash
    set -euo pipefail
    : "${EMULATOR_SDK_ROOT:?run inside nix develop .#emulator}"
    export ANDROID_HOME="$EMULATOR_SDK_ROOT" ANDROID_SDK_ROOT="$EMULATOR_SDK_ROOT"
    case "$(uname -m)" in
        aarch64 | arm64) abi=arm64-v8a ;;
        *) abi=x86_64 ;;
    esac
    avd_home="${ANDROID_AVD_HOME:-$HOME/.android/avd}"
    mkdir -p "$avd_home"
    if [ ! -d "$avd_home/{{ avd_name }}.avd" ]; then
        # PATH has the default SDK's avdmanager, which cannot see the image.
        echo no | "$EMULATOR_SDK_ROOT"/cmdline-tools/*/bin/avdmanager create avd --name {{ avd_name }} \
            --package "system-images;android-35;google_apis;$abi" --device pixel_6
    fi
    # Re-applied on every run so a changed AVD_RAM / AVD_CORES takes effect.
    config="$avd_home/{{ avd_name }}.avd/config.ini"
    set_key() {
        if grep -q "^$1=" "$config"; then sed -i "s|^$1=.*|$1=$2|" "$config"; else echo "$1=$2" >> "$config"; fi
    }
    set_key hw.ramSize "${AVD_RAM:-4096}"
    set_key hw.cpu.ncore "${AVD_CORES:-4}"
    set_key hw.lcd.width 1170
    set_key hw.lcd.height 2532
    set_key hw.lcd.density 480
    echo "AVD {{ avd_name }} ready in $avd_home"

# Boot the `gatuno` AVD headless and wait until Android finished booting; only one emulator runs at a time
emulator:
    #!/usr/bin/env bash
    set -euo pipefail
    : "${EMULATOR_SDK_ROOT:?run inside nix develop .#emulator}"
    lock="{{ emulator_lock }}"
    if [ -f "$lock" ] && kill -0 "$(cat "$lock")" 2>/dev/null; then
        echo "An emulator is already running (pid $(cat "$lock")). Run 'just emulator-stop' first." >&2
        exit 1
    fi
    if adb devices | grep -q '^emulator-'; then
        echo "Another emulator is attached to adb. Stop it first." >&2
        exit 1
    fi
    export ANDROID_HOME="$EMULATOR_SDK_ROOT" ANDROID_SDK_ROOT="$EMULATOR_SDK_ROOT"
    log=/tmp/gatuno-emulator.log
    setsid "$EMULATOR_SDK_ROOT/emulator/emulator" -avd {{ avd_name }} -no-window -gpu swiftshader_indirect \
        -no-audio -no-snapshot-save > "$log" 2>&1 < /dev/null &
    echo $! > "$lock"
    echo "Booting (log: $log)..."
    adb wait-for-device
    for _ in $(seq 1 300); do
        if ! kill -0 "$(cat "$lock")" 2>/dev/null; then
            echo "The emulator exited early; see $log" >&2
            rm -f "$lock"
            exit 1
        fi
        if [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; then
            echo "Emulator ready"
            exit 0
        fi
        sleep 2
    done
    echo "Timed out waiting for boot; see $log" >&2
    exit 1

# Shut the emulator down and release the lock
emulator-stop:
    #!/usr/bin/env bash
    set -euo pipefail
    lock="{{ emulator_lock }}"
    adb emu kill > /dev/null 2>&1 || true
    if [ -f "$lock" ]; then
        pid="$(cat "$lock")"
        for _ in $(seq 1 15); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
        kill "$pid" 2>/dev/null || true
        rm -f "$lock"
    fi
    echo "Emulator stopped"

# Save a PNG of the running emulator to screenshots/<name>.png (git-ignored)
screenshot name:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p screenshots
    adb exec-out screencap -p > "screenshots/{{ name }}.png"
    echo "screenshots/{{ name }}.png"

# Verify repo settings, labels and milestones against tools.toml (needs a token that can read merge settings)
repo-check:
    repo-sync --check
