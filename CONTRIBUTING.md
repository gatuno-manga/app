# Contributing

## Setup

Enter the dev shell and install the hooks (see the [README](README.md)):

```sh
nix develop
just setup
```

### Flutter version in CI

The Flutter version comes from `flake.lock` (nixpkgs). `ci.yml` and
`lints.yml` run through `nix develop .#ci`, a lean shell in `flake.nix` with
Flutter only, so CI and your local shell use the same version.
`release.yml` builds for Android and iOS without Nix (the flake shell is
unverified on macOS), so it pins `flutter-version` literally. When a flake bump
changes Flutter (check `flutter --version` in `nix develop`), update the pin in
`release.yml` too.

### Release signing

v1.x releases are signed with a keystore held as CI secrets. See
[docs/release-signing.md](docs/release-signing.md) for the secrets, backup and
rotation. v0.x releases are unaffected.

### CI checks for the native stack

`ci.yml` also runs `ci / native-check` (`just native-check`, split in the parallel jobs
`native-check-rust-static`, `-rust-test`, `-kotlin-lint` and `-kotlin-test`, which
`ci / native-check` waits for and fails with) and
`ci / native-build` (debug build of `android-native`, the merged-manifest
`android:process` guard, and the `android-native-debug-apk` artifact, kept for
7 days). Each job uses the `ci-native-*` shell of `flake.nix` that holds only its tools; `ci-native`
holds all of them, for local use. `native-build` also compiles the androidTest
sources (`assembleDebugAndroidTest`) and runs `just native-release-bindings`, which
builds the release library for both ABIs and its bindings (the task fails when they
export `probePanic`, `probeScreen` or `ProbeScreen`) and compiles `:testing` and
`:feature-api` against them. They run on every pull request, whatever
files it changes.

The native jobs share `.github/actions/setup-native`. It sets `GATUNO_MAVEN_MIRROR`, a
Maven Central mirror that `android-native/settings.gradle.kts` tries before Central for the
app's dependencies (plugins and `build-logic` stay on Central), and restores a Gradle and
Robolectric dependency cache that `.github/actions/save-native-cache` saves at the end of the job
even when it fails (#670, #721). The mirror is CI only and a hard dependency of those jobs: a
mirror outage fails resolution, and its checksums come from the same origin, so they are not an
integrity control. A future native release job must not use `setup-native` as it is, nor the
mirror.

Gradle verifies every dependency, plugin and build-logic artifact against
`android-native/gradle/verification-metadata.xml` (sha256, `strict` by default: a checksum
mismatch or an artifact with no entry fails the build). The checksums were taken from Maven
Central and Google, so a stale or compromised mirror, or a re-published artifact, fails CI
instead of passing. Signatures are not verified (`verify-signatures` is off: most artifacts
are unsigned or signed by keys the file would have to trust blindly). Not covered: what
Robolectric downloads into `~/.m2/repository` when a unit test starts (the `android-all` jar
and the native runtime; Robolectric fetches them itself, outside Gradle) and the Rust crates
(`Cargo.lock`). Dependencies must be pinned: a dynamic (`1.+`) or `-SNAPSHOT` version has no
stable checksum and cannot be verified.

When a dependency, plugin or the Gradle wrapper changes (a version bump in
`libs.versions.toml`, a new library), the build fails with "Dependency verification failed".
Run `just gradle-verification-update` in the `ci-native` shell, review the diff (every new or
changed checksum must belong to the dependency you touched; an unexpected change to an
unchanged version is a re-published artifact: stop and investigate) and commit the file with
the change. The recipe starts from an empty Gradle home and without the mirror, deletes the
file and rewrites it from the tasks CI runs (`just native-check`, `native-build` and
`native-release-bindings`); when a CI job starts resolving a new configuration, add its task to
the recipe. A dependency-update bot must run the recipe too, or its pull requests fail until
someone does. Never fix a failure with `--dependency-verification=off` or by editing a checksum
by hand.

Then run `just licences-gen` and commit `licences.json`: the About page shows the licence of every
Maven module of the release build, of every crate linked into the Rust library, of the fonts and of
the icons (#894). The list comes from the POMs and the crates, and `just licences-check` (part of
`just native-check`) fails when it is stale, also after a change of `Cargo.lock` or of the Rust
toolchain, or when a dependency has no licence the app accepts. The accepted ones are `ACCEPTED` in
`tool/licences.py`; read the terms of a new one before you add it.

`ci / native-instrumented` passes when the instrumented tests of every module do. They run in two
jobs with an emulator each, `ci / native-instrumented-held` (the slowest class of `:device-tests`)
and `ci / native-instrumented-rest` (every other test, so a new one needs no line anywhere). Neither
builds: `ci / native-build` builds the debug APK and the test APKs (`just native-test-apks`), and the
emulators boot meanwhile, in the small `ci-native-emulator-run` shell. `tool/run-test-apks.py` then
runs the tests with `am instrument` and prints each with its time. Locally `just native-instrumented`
runs them all through Gradle. `ci / changes` compares the changed files with `android-native/`,
`crates/`, `Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, the `justfile` and
`.github/`, and when none matches no emulator starts and the check ends green. The jobs enable KVM
for the runner user and fail when `/dev/kvm` is still not writable, run each test once
(no retry) on the API level of `just avd`, and upload the logcat as an artifact when they fail (the
stack of a failed test is in the log). An emulator that boots without its networks (below) is booted
again, at most twice (`tool/boot-emulator.sh`); an `adb uninstall` that fails is tried again and its
reason printed, an emulator that went away fails the job at once, and every step has a time limit. A criterion that names another API level is a run
by hand, recorded in its pull request.

Before the build, `just native-instrumented` (in CI, a step of each job) waits for the device to have a
validated Wi-Fi and validated mobile data, which the download tests need
(`tool/await-networks.sh`). It recovers each once, the Wi-Fi by switching it off and on and the
mobile data with airplane mode; about a minute and a half later it fails and lists the networks it
found. On an emulator it also joins the Wi-Fi of the emulator by name. In CI,
`tool/boot-emulator.sh` then stops the emulator and boots it again with its data wiped, and the job
fails after three boots; a warning in the log says so each time.

## Claude Code setup

The repo ships `.claude/settings.json` for [Claude Code](https://claude.com/claude-code).
It is read after you trust the folder, and it sets:

- **Allowed without a prompt**: the `just` recipes (without arguments),
  `dart format .`, `dart analyze`, `dart fix --apply|--dry-run`,
  `flutter pub get`, `flutter test`, a fixed set of `git diff|log|show|branch`
  forms, `git status`, `git fetch [origin]` and read-only `gh`
  (`issue view|list`, `pr view|list|checks`). Push, merge, `gh pr create`, `gh issue edit`,
  `gh api` and other git, `just`, `dart` or `flutter test` forms still ask.
  Test and analyze run Dart code, so approving an edit to a test file is
  approving code that runs.
- **Denied**: reading or editing secrets (`.env` and `*.env` files, keystores,
  `key.properties`, `*.p12`, `*.p8`, `*.mobileprovision`, `*.cer`, `*.pem`,
  `*.key`, `google-services.json`, `GoogleService-Info.plist`). This is not a
  sandbox: it covers the file tools and the shell readers Claude Code
  recognises (`cat`, `head`, ...), not `grep -r` or scripts.
- **Figma plugin**: `figma@claude-plugins-official` is enabled for the project
  (it bundles the Figma MCP server and skills such as `figma-use`). Enabling
  does not install it: run this once per clone, then restart Claude Code or run
  `/reload-plugins`, and sign in to Figma when asked:

  ```sh
  claude plugin install figma@claude-plugins-official --scope project
  ```

  The project setting overrides a user-level `false`. To opt out on your
  machine, set the plugin to `false` in `.claude/settings.local.json`.

Keep personal overrides in `.claude/settings.local.json`; it is gitignored.
Never commit tokens or personal paths.

## Running on an emulator

To see the app running, or to attach screenshots to a pull request, use the
headless Android emulator. It lives in its own shell so the default and CI
shells do not download it or its system image (about 1.5 GB). It is Linux
only: the tasks use `setsid` and `/proc`, and the emulator needs KVM:

```sh
nix develop .#emulator
just avd         # once: creates the `gatuno` phone AVD (Android 15, google_apis)
just emulator    # boots it headless and waits until Android is ready
flutter run -d emulator-5554
just screenshot home   # writes screenshots/home.png (git-ignored)
just emulator-stop     # when you are done
```

There are two profiles, both from the same system image. `just avd` and
`just emulator` take the profile as an argument and default to `phone`:

| Profile | AVD | Screen | Window |
| --- | --- | --- | --- |
| `phone` | `gatuno` | 1170×2532 px at 480 dpi | 390×844 dp, the Figma mobile frames |
| `tablet` | `gatuno-tablet` | 1668×2388 px at 320 dpi | 834×1194 dp in portrait, 1194×834 dp in landscape, the Figma tablet frames |

```sh
just avd tablet
just emulator tablet
just emulator-rotate landscape   # 1194×834 dp; `portrait` goes back, no argument toggles
```

Use the tablet AVD for tablet screenshots instead of resizing the phone one with
`adb shell wm size`. `just emulator` also clears any leftover `wm size` /
`wm density` override and disables the lock screen, so neither profile asks for
a PIN or swipe after boot. Rotation turns auto-rotate off, so the chosen
orientation stays until you change it; it can take a few seconds to apply.

Each profile defaults to 4 GB of RAM and 4 cores. Set `AVD_RAM` (in MB) or
`AVD_CORES` before `just avd` to change that on a smaller machine; the setting
applies to the profile you pass. The AVDs are created under `$ANDROID_AVD_HOME`
(default `~/.android/avd`), because the Nix store is read-only.

`just emulator` runs one emulator at a time, whatever the profile (see "Shared emulators for agents" below for several): it refuses
to start while another one holds its lock or is attached to `adb`, so stop it
with `just emulator-stop` first. Several worktrees share the machine's one
emulator, so a tablet task and a phone task take turns.

### Shared emulators for agents (lock per AVD)

Four AVDs exist per machine, never more: `gatuno-phone-1`, `gatuno-phone-2`
(Pixel 6 profile, 1170x2532 at 480 dpi) and `gatuno-tablet-1`, `gatuno-tablet-2`
(Pixel Tablet profile, 1668x2388 at 320 dpi). They share one system image
(Android 15, google_apis, x86_64, about 3.5 GB in the Nix store) and live in
`~/.android/avd`; each takes about 1 GB after its first boot. Create them once
from `nix develop .#ci-native-emulator` with the loop in the "Create" step below.
`just avd` and `just emulator` keep working for the single `gatuno` /
`gatuno-tablet` pair on `emulator-5554`; use the commands here when several agents
share the machine.

Budget: each emulator needs about 3 GB of RAM (`hw.ramSize=3072`) plus about 4 GB
resident and 2 to 4 cores, so run at most TWO at once, and only with hardware
acceleration (`ls -l /dev/kvm` must exist). Without `/dev/kvm` (a VM with no nested
virtualization) the emulator falls back to software emulation and Android 15 does
not finish booting in 20 minutes, so do not plan on instrumented tests there.

Create (once):

```sh
nix develop .#ci-native-emulator -c bash -c '
  export ANDROID_HOME=$EMULATOR_SDK_ROOT ANDROID_SDK_ROOT=$EMULATOR_SDK_ROOT ANDROID_AVD_HOME=$HOME/.android/avd
  am=($EMULATOR_SDK_ROOT/cmdline-tools/*/bin/avdmanager)
  for n in 1 2; do
    echo no | ${am[0]} create avd --name gatuno-phone-$n  --package "$EMULATOR_SYSTEM_IMAGE" --device pixel_6
    echo no | ${am[0]} create avd --name gatuno-tablet-$n --package "$EMULATOR_SYSTEM_IMAGE" --device pixel_tablet
  done'   # then set hw.ramSize=3072 in each config.ini
```

Start, use, stop: one recipe takes the lock of the AVD, boots it, runs a command, stops
the emulator by pid and frees the lock, also when the command fails or is interrupted:

```sh
nix develop .#ci-native-emulator -c just with-emulator gatuno-phone-1 just native-instrumented
# or a shell to work in; the emulator lives until it exits
nix develop .#ci-native-emulator -c just with-emulator gatuno-phone-2 bash
```

The command finds the serial in `ANDROID_SERIAL`, which `adb` and Gradle both read; each AVD
has its own (5560 phone-1, 5562 phone-2, 5564 tablet-1, 5566 tablet-2). The recipe fails at
once when the AVD is in use or two emulators already run; it does not wait.

Rules: use `$ANDROID_SERIAL` (`adb -s <serial>` outside the command), never plain `adb` with
another device attached; never `pkill`; never `./gradlew --stop`; run Gradle with
`--no-daemon` when another agent builds in the same checkout. If you boot an emulator by
hand instead, keep two things the recipe (`tool/with-emulator.sh`) does:

- Take `flock` on `/tmp/gatuno-emulator-<avd>.lock` and close its descriptor for every
  child, `adb` included (`9>&-`), not only the emulator: an `adb` server started with it
  open keeps the lock after your shell exits.
- Set `ANDROID_HOME` and `ANDROID_SDK_ROOT` to `$EMULATOR_SDK_ROOT` for the emulator alone:
  that SDK has no NDK and no `android-36`, so Gradle cannot build with it.

### Against a local server

The app reads the server URL from the welcome screen, so point it at the `api`
repository running on your machine. Agents follow the `api-stack` skill
(`.agents/skills/api-stack/SKILL.md`), which also covers the current
breakages, adding books and the emulator port forwarding:

1. In the `api` repository (its README has the current compose commands), copy `.env.example` to `.env` (git-ignored) and fill
   in the secrets, then start the stack:
   `docker compose -f docker-compose.common.yml -f docker-compose.dev.yml up -d --build`.
   Some services fail on a fresh stack today; the `api-stack` skill lists
   the known breakages and their workarounds.
   The api refuses to boot with the example placeholders for
   `ANDROID_SHA256_FINGERPRINTS` (any SHA-256 hex fingerprint will do locally)
   and `VAPID_PUBLIC_KEY` / `VAPID_PRIVATE_KEY` (`npx web-push generate-vapid-keys`).
2. On the emulator, `localhost` is the emulator itself. Page and cover URLs
   point at the object storage on `localhost:9000`, so forward both ports and
   keep the default `http://localhost:3000/api` on the welcome screen
   (`API_PORT` is `3000` in `.env.example`):
   `adb -s emulator-5554 reverse tcp:3000 tcp:3000` and
   `adb -s emulator-5554 reverse tcp:9000 tcp:9000`. Without them,
   `http://10.0.2.2:3000/api` reaches the api, but images do not load.
3. Sign in with the `USERADMIN_EMAIL` / `USERADMIN_PASSWORD` admin that the api
   seeds from its `.env`. Never commit that file or paste its values into issues
   or pull requests.

### Screenshots in pull requests

For a screen change, take the screenshot with `just screenshot <name>`, then
attach it to the pull request next to the Figma frame (drag the PNG into the
description or a comment). Do not commit the `screenshots/` folder.

## Building the Rust core for Android

The native app in `android-native/` loads the Rust core (`crates/ffi`) through UniFFI.
Gradle builds it: `just native-build` (or any `assemble*` task) runs `cargo ndk` for
`arm64-v8a` and `x86_64`, then generates the Kotlin bindings from that build, so nothing
generated is committed. Debug and release each build their own library and bindings;
only debug enables the `test-probes` feature (`Core.probePanic()` and the probe screen
object of `Core.probeScreen()`, used by the instrumented tests).

- Run inside `nix develop`: the build needs `cargo`, `cargo-ndk` and `ANDROID_NDK_HOME`
  (the shell sets it) and fails with a message when the NDK is missing. A Gradle daemon
  started outside the shell has no `cargo`: run `./gradlew --stop` first.
- The Android half of rustls-platform-verifier comes from its GitHub Maven repo at the
  version of the `rustls-platform-verifier-android` crate in `Cargo.lock`. The AAR is
  checked against `android-native/gradle/rustls-platform-verifier.sha256`: after a
  verifier bump, the build fails with the new checksum; review the AAR, then re-pin.
- The instrumented tests need a device. With an emulator running (`just avd`, then
  `just emulator`, inside `nix develop .#ci-native-emulator` or `.#emulator`; see
  "Running on an emulator"), `just native-instrumented` runs those of every module.
  CI runs the same tests in two jobs behind `ci / native-instrumented`.
- An instrumented test of `:app` runs inside the app, so it cannot kill it, and the system lets
  an instrumented app start a foreground service from the background, which it refuses the app
  itself. A test of such behaviour goes in `:device-tests`: its tests run in a process of their
  own, drive the installed debug app with shell commands and with `DownloadsProbe` (a receiver
  of the debug build that only the shell can reach), and read what the system reports. They run
  after those of the other modules: `./gradlew :device-tests:connectedDebugAndroidTest` runs
  them alone. Each of its tests switches the device to Wi-Fi first (`svc wifi`, `svc data`) and
  fails at once when no validated unmetered network comes; some also need the emulator's mobile
  data. Their server is on the loopback of the device, so a test takes the network and the server
  away separately (`DeviceNetwork`, `FakeApi`).
- `just rust-check` also runs `rust-clippy-android`, which lints the JNI code the host
  build skips, and `rust-check-unwind`, which rejects `panic = "abort"`.
- The release library is built with the `[profile.release]` of the root `Cargo.toml`
  (optimised for size, fat LTO). The reason for each setting is beside it; after changing
  one, run `just native-size` and update
  [`docs/reports/rust-core-size-and-benchmarks.md`](docs/reports/rust-core-size-and-benchmarks.md).
  `just native-release`, which `native-size` runs first, also runs the test that the optimised
  build still unwinds a panic. cargo skips LTO, with no warning, for a unit that also builds
  an rlib, and `gatuno-ffi` declares one for its integration tests: the Gradle task passes
  `--crate-type cdylib` (`RUST_CARGO_ARGS`), and `just rust-profile-guard`, part of
  `just rust-check`, fails when the flag or the LTO is lost.

## Rust tests

Rust tests use the fixtures and the paused-time runner of `crates/testkit`, from `tests/`
directories only. The rules (paused time, no fixture under paused time, fakes, the
`test-support` and `test-roots` features) are in [`crates/testkit/README.md`](crates/testkit/README.md);
`just rust-arch` and `just rust-feature-guard` enforce the parts that can be checked.
`just rust-test` runs the workspace tests, then the tests of every crate that declares
`test-roots` again with that feature on (the TLS tests).

### The contract with the api

`just contract-test` runs the crates of the app against a real api, with no mock:
`crates/ffi/tests/contract/`. It needs docker and nothing else. The api is built
from its source at a tag (the one in `tool/contract/api-version`, or the one you
name) the first time, which takes several minutes, and runs with its database,
queue, search, storage and broker in containers named for the run, on free ports
of loopback, with test data only. They are removed at the end, after a failure and
an interrupt too; the image of the api stays for the next run
(`docker image rm gatuno-contract-api:<tag>`). No `.env` file is read.

Run it when you add or change a call, and when the minimum api changes. A test
that fails names the call whose answer is not what the crate reads; the log of
the api is in `target/contract/`. In `just rust-test` these tests are ignored.

CI runs it (`.github/workflows/contract.yml`, not a required check) every week, by
hand ("Run workflow" in the Actions tab) and on a pull request that changes the
workflow, `tool/contract/`, the contract tests or the recorded answers. A change to
a crate alone does not start it. The image of the api is kept as the workflow
artifact `contract-api-image-<tag>` for 90 days, so only the first run of a version
builds it; delete the artifacts of that name to build it again.

To raise the api version the test runs against:

1. Write the new tag in `tool/contract/api-version`, the one place that names it.
2. Run `just contract-record`, then `just contract-test`, and fix what no longer fits.
3. Commit the file, the recorded answers and the fixes in one pull request. Its
   contract run builds the image of the new version once.

The minimum api the app accepts is a separate constant (`MINIMUM_API` in
`crates/app/src/bootstrap/mod.rs`); raising the tag does not change it.

The fixtures of the other tests start from `crates/testkit/recorded/`, the answers
of the same api (`gatuno_testkit::recorded`). `just contract-record` writes them
again; commit the result and never edit one by hand. A body written by hand says
why it is.

### Benchmarks

A hot path of a crate has a [divan](https://docs.rs/divan) benchmark under its `benches/`
directory (a `[[bench]]` target with `harness = false`), written against the public API of
the crate and the fixtures of the testkit. `just rust-bench` runs them with the release
profile and prints the timings; `just rust-bench-check`, part of `just rust-check`, runs each
once as a test, so they compile and their operations succeed. No gate reads a timing. A
benchmark is not a test, so it has no `unwrap`: pass every result of the set-up and of the
measured operation through `gatuno_testkit::bench::counted` and end `main` with
`bench::verdict()`, or a failing operation is timed and reported as a result.

The baseline, the size of the release library and the reasons for `[profile.release]` are in
[`docs/reports/rust-core-size-and-benchmarks.md`](docs/reports/rust-core-size-and-benchmarks.md);
`just native-size` prints the sizes again.

### Store migrations and the release snapshot

A crate that owns tables implements `gatuno_store::Migrations` and returns one
`MigrationSet`; no foreign key may leave the set (point at another crate's row by id).
`crates/capabilities/store/snapshots/previous-release.sql` is the schema of the previous
release, and the upgrade test migrates a store built from it. At each release tag, run
`just store-snapshot` and commit the file, so the next release's migrations are tested
against the schema users have. Until the first crate owns a table it writes the fixture sets.

## Adding a feature to the native app

The rules these steps serve (layers, orchestration, errors, credentials, single
process) are in the "Native stack" section of `AGENTS.md`.

The native app is laid out in tiers: features, capabilities, domains and the app crate,
and a Kotlin module per feature. Which crate a feature or a parity row belongs to is in
[`docs/architecture/README.md`](docs/architecture/README.md) ("Tiers and crates").

Filling a feature in edits only its own files: `crates/features/<name>/` in Rust and
`android-native/features/<name>/` in Kotlin.

The Kotlin modules under `android-native/features/` are `welcome`, `authentication`,
`profile`, `settings`, `app-lock`, `home`, `browse`, `book-details`, `reader`, `library`
and `book-requests`. A feature has a Rust crate only when it has a use case:
`welcome` is a Kotlin module alone.

- **Kotlin** discovers features on its own. `settings.gradle.kts` includes every directory
  under `android-native/features/` that has a `build.gradle.kts`, `:app` depends on all of
  them, and a module's `FeatureEntry` is found by
  `ServiceLoader` through `META-INF/services/com.gatuno.featureapi.FeatureEntry` inside the
  module. A module's build file is one line (`id("gatuno.android.feature")`); the plugin
  wires Compose, navigation, `:feature-api` and the shared contract test. `just
  feature-sample-check` adds a throwaway module and proves nothing else needs editing.
  The plugin also gives every feature, the Kotlin-only ones included, `:core` (the UniFFI
  bindings) and `:design-system`, and `:testing` for its tests.
- **A page the user must not leave yet** (backup codes nobody saved) calls `HoldPage(context.holds,
  onLeave)` of `:feature-api` while that is so, and says why in `onHeld`, in a live region (#866).
  The shell then holds every way out of it but another tab; it never holds the end of a session.
- **Destinations and routes.** A `FeatureEntry` is the screens for the app crate's destinations:
  `screen(destination)` returns the screen (`FeatureScreen`, which takes a `ScreenContext(core,
  tabReselected)`: build the ViewModel with `screenViewModel(context.core, ::MyViewModel)`) or `null` for a destination the module does not own, and `slot(slot)` returns the
  composable of a `FeatureSlot` (today the lock cover; it is given the `Core`) or `null`; `FeatureRegistry` fails when
  two entries answer for the same destination or slot. A back-stack entry is a navigation-compose
  `NavBackStackEntry` whose route is one of the `@Serializable` types in
  `com.gatuno.featureapi.route`; it is the `ViewModelStoreOwner` and saved-state owner of a
  screen. A new destination variant needs its route type and its case in `DestinationCodec`
  (`toRoute` is a `when` with no `else`; `toDestination` answers `null` for a route that does not
  convert). Route fields are flat: a primitive, a string or an enum, a nested closed type is
  flattened into such fields, and no route has a field of another route type, so no `NavType`
  and no `typeMap`.
- **`:design-system`** (`android-native/design-system`, namespace `com.gatuno.designsystem`)
  is the one shared UI module: the theme (`...designsystem.theme`), atoms
  (`...designsystem.components.atoms`), molecules (`...designsystem.components.molecules`),
  the book molecules two features share (`...designsystem.components.molecules.book`) with the
  quick actions of a book card (`BookActions` in the ViewModel of the screen, `BookActionsHost`
  around its page, #611), the
  image atom, and the `common`, `error` and `offline` strings, and the
  template of a settings sub-page (`SubPage`, `...designsystem.components.templates`). It
  depends on `:core`, on `:feature-api` and on no feature. An image of the server is drawn with `AppImage` (`...designsystem.components.atoms`)
  and never with Coil directly: its loader (`...designsystem.image`) has the one fetcher that
  asks the Rust core for a file, no disk cache and no network artifact ("Images" in
  `docs/architecture/README.md`). Its size, corners and error tile come from an
  `ImageStyle`: use a preset (`Slot`, `Cover`, `RowCover`, `avatar(size)`) or `sized` for a
  slot the layout sizes. A screen test answers the images itself: script a `ScriptedImages`
  of `:testing` (`pictureFile` writes a picture that decodes), set it as `FakeCore.images`,
  and wrap the screen in `ImagePathsProvider(imagePathsOf(core), EmptyCoroutineContext)`,
  so that the image loads, shows or fails as the test rule runs. An image with no answer is
  a miss. Without a provider an image asks the `Core` of the process. The package names matter: the detekt rules exempt code by package segment (`theme`
  for tokens, `components.atoms` for raw Material widgets). A feature's own atoms go in
  `<feature namespace>.components.atoms` for the same reason. The colour schemes, typography,
  fonts and dimensions of the theme are generated from `.impeccable/design.json`: change a token
  there, run `just design-tokens-gen` and commit the output. It writes the DTCG copy
  `.impeccable/tokens.json`, renders the Kotlin from it with `tools design generate` (the
  templates are in `design/templates/`) and rewrites `design/rules.json`, the catalogue of the
  design lints. `just design-tokens` (also in `just native-check`) fails when any of them is
  stale or `tools design check` fails, the `[[design.constraints]]` of `tools.toml` included.
- **Generated objects and fakes.** Feature code gets a generated UniFFI object from `Core` or
  from a method of another object and never constructs one; only `Core` has a UniFFI
  constructor (a test in `crates/ffi` fails otherwise), and `Core` itself is built only by its
  accessor (#564). JVM and Robolectric tests cannot load the Rust library, so a test passes
  `FakeCore` from `:testing`, whose accessors return fakes. A fake subclasses the generated
  class through its `NoHandle` constructor, overrides what the test needs, and lives in
  `:testing` (`FakeCore`, `fakes/`); a method it does not override fails the test. Fakes name
  no member that only the debug bindings have. The detekt rule
  `NoGeneratedObjectConstruction` fails `NoHandle` and `Core(...)` outside `:testing`, and a
  star import of `com.gatuno.core.ffi`.
- **Screen state** (#587). The Rust core owns the state of a screen, in one object per
  screen. On the Rust side a feature crate exports one UniFFI object per screen, built from
  the inputs of the screen's destination by a method of the feature's object (it has no
  UniFFI constructor), with a method that answers the current state, a state stream
  (`subscribe_state(listener)` over the bridge of `crates/ffi/src/stream.rs`) and commands;
  every one of them passes the gate. Nothing of it is saved: after process death the object
  is built again from the inputs. `crates/ffi/src/probe_screen.rs` is the sample, behind
  `test-probes`. On the Kotlin side there is one ViewModel per screen, not per task, and it
  extends `ScreenViewModel<Route>` of `:feature-api` (`com.gatuno.featureapi.screen`); the
  detekt rule `ViewModelBaseClass` fails any other `ViewModel` or `AndroidViewModel`
  supertype under `android-native/features/`. The screen gets it with
  `screenViewModel(core, ::MyViewModel)`, whose owner is the `NavBackStackEntry`: a
  configuration change keeps it, and removing the entry clears it. In the ViewModel,
  `handle(create, current, updates)` creates the object (`create` is the one place it comes
  from: a call of a `Core` accessor or of an object method, with what it needs from the
  route), starts its `StateFlow` at the current state, so the first composition has a state
  and the base class adds no loading state of its own, follows the stream (a `watchFlow` the feature
  writes over `subscribeState`) and closes the object in `onCleared`. A screen with two
  independent parts calls `handle` twice; a Kotlin-only feature calls it never and still
  gets `Core` and its route. The ViewModel is built on the main thread while the screen is
  composed, so the method that creates an object and its `state()` touch only memory
  (`crates/ffi/src/screen_guard.rs` fails `just native-check` when one of them blocks or
  reaches a store, a file or the network); anything
  that needs I/O is a loading variant of the feature's own state, which the object starts
  with and replaces through the stream. A command goes through `handle.command { it.retry() }` (or
  `command { }` with no handle), which does nothing once the ViewModel is cleared. A command the core refuses
  (`ErrorCode`) is caught by the base class and handed to `refused(error)`, which the
  ViewModel overrides to keep it as presentation state; an error enum of the feature's own
  crate is caught in the command. The inputs are the
  route, read from the saved state of the entry with `toRoute` and no `typeMap`; a screen
  whose inputs change while it is open (the reader's chapter and page) saves them with
  `replaceInputs(route)`, and they are all that is saved: no secret, no Rust state.
  `ProbeScreenViewModel` (debug source set of `:feature-api`) is the sample. In a test, the
  fake of a screen object subclasses the generated class through `NoHandle` and hands its
  overrides to a `FakeScreenObject` of `:testing` (set the state, read the commands, script
  an answer, read whether it was closed); build the ViewModel with
  `screenInputsOf(route)` and end the test with `assertClosesItsHandles(viewModel, fakes...)`,
  which clears the ViewModel and fails when an object is still open, was closed twice or
  still has a subscription. A fake of a member only the debug bindings have goes in
  `android-native/testing/src/debug/`, never in the main source set.
- **The `Core` accessor.** `Core` is reached through `awaitCore(context)` in `:core`
  (`com.gatuno.core.start`), a suspend function that builds it once per process and answers
  `CoreInit.Ready` or `CoreInit.Failed` with the typed init error. Never block on it: the
  detekt rule `NoBlockingOnCoreAccessor` fails a `runBlocking` whose block names it, and a
  file that imports both, outside test source sets. A failed init is tried again only by
  `retryCoreInit`, which the init-error screen calls, or in a new process. In the shell
  (`:app`) a Worker extends `CoreWorker` (a failed init is `Result.retry()`) and a foreground
  service extends `CoreForegroundService` (`startForeground` comes before the wait); both take
  the accessor as `CoreStart`, which a test replaces with a fake over `FakeCore`. A callback
  passed in the config record (the secret store, the biometric prompt) never calls the
  accessor.
- **Log files** leave the app through one provider, `LogFileProvider` in the manifest of
  `:app`. Build the content URI, the share intent and the view intent with `LogFileIntents`
  from `:core` (`com.gatuno.core.logs`); a feature module fakes the interface in its tests
  and declares no provider for log files.
- **Rust** has no feature registry: a feature crate is plain `domain`, `application` and
  `adapters` modules. A brand-new feature crate adds itself to the workspace `members` and to
  the `crates/ffi` dependencies.
- **Wiring.** What a feature is built over goes in its own file,
  `crates/ffi/src/<feature>.rs`, as `impl Feature for <Object>` (the trait is in
  `crates/ffi/src/start/feature.rs`): `build(gate, over)` takes what it needs from the
  capabilities and domains in `over`, and a feature that owns tables returns its set from
  `migrations()`. `crates/ffi/src/start/mod.rs` already calls both for every feature and
  does not change when a feature gains a wiring; only a brand-new feature crate adds its
  lines there and in `accessors!` of `core_object.rs`.
- **Errors** are of two kinds and do not mix. The *shared* set is one closed enum,
  `ErrorCode` in `gatuno-core`, for codes more than one crate returns (offline, unauthorized,
  and so on); its strings live in `:design-system` (#392). An error only one crate can
  produce (a wrong MFA code, storage full, "server too old", an init error, a prompt
  outcome) is an enum in that crate, crosses the FFI through that crate's own file under
  `crates/ffi/src/`, and has its strings in the Kotlin module that shows it. A per-crate
  error wraps a shared code when the operation can also fail with one. A new shared variant
  comes with its `ffi` mapping and its string in both languages. No message string crosses
  the FFI to be parsed or shown: Kotlin maps a code to a string resource and never shows
  the code.
- **Ids** that more than one crate uses are newtypes in `gatuno-core`. One that crosses the
  FFI is a name in `crossing_newtypes!` in `crates/ffi/src/core.rs`, a `custom_types` block
  in `crates/ffi/uniffi.toml` and a `@JvmInline value class` in
  `android-native/core/.../ids/`; a test fails when the three differ.
- Implement the feature in its crate and a `FeatureEntry` in the module (replace the
  `PlaceholderFeature` delegate).

## Compose tests

Compose UI tests are JVM unit tests run by Robolectric (SDK 34, set once in
`:testing`'s `robolectric.properties`), so `just kotlin-test` runs them with no device.

- Add `testImplementation(project(":testing"))` to a non-feature module; feature
  modules get it from `gatuno.android.feature`. It brings `createComposeRule`,
  Robolectric, navigation and two helpers: `stringRes(id)` and
  `ComposeContentTestRule.setContentWithNavHost(start) { navController -> ... }`.
- `FeatureNavigationTest` in `:feature-api` is the sample: render, click a tagged
  node, assert on text. Assert on semantics, not pixels.
- There are no screenshot tests yet; see `docs/decisions/0003-compose-screenshot-tests.md`.

## Issues

Open an issue with one of the forms in `.github/ISSUE_TEMPLATE/`. Each form
sets a `type:*` label; add one `area:*` label too. The labels are defined in
`tools.toml`; `tools repo check` fails when this list drifts from it:

<!-- labels:start -->
- `type:feat`: New behaviour or capability
- `type:fix`: Something is broken
- `type:docs`: Documentation, guides, specifications
- `type:chore`: Tooling, housekeeping, dependencies
- `type:refactor`: Restructure without changing behaviour
- `type:test`: Tests and test infrastructure
- `type:ci`: CI/CD pipelines and workflows
- `type:design`: Figma design work: frames, components, variables
- `area:app`: General app code, cross-cutting or uncategorised
- `area:reader`: Chapter readers (image, PDF, EPUB)
- `area:library`: Book listing, collections, downloads
- `area:auth`: Authentication, MFA, profile and security
- `area:sync`: Real-time and reading progress sync
- `area:ci`: CI/CD, build and release tooling
- `area:docs`: Documentation and specifications
<!-- labels:end -->

The `epic` form applies `type:feat`, since there is no epic label.

Each form pre-fills a `<type>: ` title prefix, which `tools repo check`
requires. It marks the issue title only; it is not a commit or pull request
type.

### Design issues

`type:design` is for work whose deliverable lives in the Gatuno Figma file:
frames, components, variable bindings, breakpoints. File it with the `design`
form. The rules of the file are in [`docs/figma.md`](docs/figma.md).

- Use the area of the feature being designed, or `area:app` for cross-cutting
  work (navigation shell, shared components, token bindings). Never
  `area:docs`, even when `DESIGN.md` also changes.
- An issue that changes both Figma and code keeps its code type (`type:fix`,
  `type:refactor`, ...).
- `type:design` has no branch or commit type. If the issue also updates
  `DESIGN.md` or `.impeccable/`, that change goes on a `docs/<issue>` branch
  with `docs(scope): ...` commits.
- Close it with a comment that links the finished frames (Figma node-id URLs)
  and ticks the acceptance criteria. A Figma-only issue has no pull request, so
  close it by hand; when a `docs` pull request closes it, post the comment
  before merging.

### Milestones

Every open issue has a milestone. They are declared in `tools.toml`
(`[github.milestones]`), and `tools issues check` fails for an open issue
without one:

- `vX.Y.Z`: the release the issue ships in. Pick the earliest release the work
  fits, or a later one when it is planned further out.
- `backlog`: work nobody has scheduled yet. Move the issue to a release
  milestone when it is planned.

An epic goes in the release of its latest child, or a later one when something
blocks it. The `release` rule fails when a child sits in a later release than
its open parent, or a blocker in a later release than the issue it blocks;
`backlog` has no release order, so it is exempt. Add a new release milestone by
declaring it in `tools.toml` and running `tools repo milestones sync`.

The pre-push hook runs `tools issues check`, which validates the label, cycle,
milestone and release rules.

### Starting a task

A task may start only when it has no open blocker and none of its ancestors
(its story, its epic) has one. A blocker on a story or an epic is inherited by
every issue under it and is not repeated on them. A blocker in another
repository counts while it is open. A `type:design` task is the exception: it
does not inherit its ancestors' blockers and may start when its own blockers
are closed.

A coordinator or a contributor picks work from the ready query,
`tools issues ready` (a `tools` subcommand, tracked in
[jaoppb/tools#209](https://github.com/jaoppb/tools/issues/209)), and does not
open a pull request for an issue the query does not list. Until the flake
carries a `tools` version that has it, apply the rule by hand: read the
blockers of the task, of its story and of its epic (`gh issue view`, or the
blocked-by list of each issue) and start only when none is open.

## Branches and commits

- Branch from `main`, named `<type>/<issue>` (for example `docs/42`).
- Use [Conventional Commits](https://www.conventionalcommits.org):
  `type(scope): subject`, with the same types as the `type:*` labels except
  `design`, which is a label only (see [Design issues](#design-issues)).
- Reference the issue in the pull request body with `Closes #N`. A parent
  issue is only `Refs`.

## Checks

Run `just check` before pushing. It runs two gates, each also available alone:

- `just flutter-check`: format check, `dart analyze` (which, unlike
  `flutter analyze`, reports the `gatuno_lints` plugin diagnostics), the tests,
  the lint-rule tests, the design token check and `just l10n-check` (fails when
  `lib/l10n` is not what `flutter gen-l10n` generates).
- `just native-check`: `just rust-check` (format, clippy for host and Android,
  tests, one run of each benchmark, unwind guard, release profile guard, the test-only
  feature guard and its self-test, verifier guard, architecture boundaries), `just licences-check` (the licences the
  About page shows are those of the release build), `just kotlin-lint` (detekt and
  ktlint on `android-native/` with the cosmo limits, and the tests of the custom
  rules in `android-native/detekt-rules/`), `just kotlin-typed-lint` (the design
  lints and the detekt rules that resolve types), `just kotlin-test` (Gradle unit
  tests, including the Compose tests, which run on the JVM with no device; it also
  builds the Rust core)
  and the `android:process` guard. It needs cargo-ndk and the NDK: use the
  default or the `ci-native` nix shell.

`just kotlin-fmt` fixes ktlint's formatting findings. The thresholds live in
`android-native/config/detekt/detekt.yml` and, for the parameter limit of other
functions and constructors (3), in `typed.yml`; the `@Composable` functions are
bounded by the `ComposableParameterCount` rule (`modifier` does not count, 4
other parameters at most) and are exempt from the no-Boolean-parameter rule
because `enabled: Boolean` is how Compose APIs look.

`just kotlin-typed-lint` runs detekt with type resolution over the main, debug
and unit test sources (`android-native/config/detekt/typed.yml`): the rules
detekt 2 runs only with types, and the Compose design lints of `jaoppb/tools`
(`design/...` findings). The design lints take their rules and severities from
`[design]` in `tools.toml` through `design/rules.json`, and leave test sources
alone. A justified exception is a `@Suppress("<rule>/<severity>")` on the line,
with the reason in a comment, such as `@Suppress("atoms-location/warning")`.

A pull request that changes `.github/` or `tools.toml` runs `tools actions check`
(`just repo-check`): a pinned SHA is the release its comment names. Whether each
action is at its latest major is not checked there, since a release by somebody
else would fail it: the "Actions latest" workflow checks that weekly and by hand
(`just actions-latest`, rules in `tool/actions-latest.toml`).

If you add or change user-facing strings, run `just l10n`. If you change
generated code inputs, run `just gen`.

### Changing behaviour that has a parity row

The native app must match the v0.4.1 behaviour listed in `docs/parity/`. When an
issue deliberately changes a row (a design or a decision), edit the matching
`docs/parity/<feature>.md` in the same pull request: change the row, or add a
gap entry, with the reason, and cite the row ID (for example `AUTH-C3`) in the
pull request body. Never renumber or reuse an ID. See "Amending a row" in
`docs/parity/README.md`.

## Pull requests

- Title in conventional format, for example `docs: improve project documentation`.
- Fill in the pull request template.
- Merge commits only: squash and rebase merges are disabled, and branches are
  deleted after merge (see `tools.toml`).
