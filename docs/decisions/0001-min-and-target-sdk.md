# 0001: minSdk 34 and targetSdk 36 for the v1.0.0 Android app

- Status: accepted
- Date: 2026-12-02
- Issue: #335 (part of #332 and #331)

## Context

Milestone v1.0.0 rewrites Gatuno as an Android-only app: a Rust core behind
UniFFI and Kotlin Jetpack Compose screens (decisions in #331). The Flutter app
takes both levels from the Flutter Gradle plugin (`flutter.minSdkVersion`,
`flutter.targetSdkVersion` in `android/app/build.gradle.kts`), so no value was
ever chosen on purpose. The new Gradle project has to pick them.

The choice sets which platform APIs the code can call without compatibility
branches, and which Android behaviour changes the app must honour. The app is
self-hosted and has no iOS users to carry, so reach matters less than a small,
uniform code path.

## Decision

- **minSdk 34** (Android 14).
- **targetSdk 36** (Android 16).
- **Policy:** raise targetSdk to the newest stable API before each Google Play
  target-API deadline, in its own change, after checking the behaviour changes
  of that release. minSdk only moves up, and only by a new decision record.

## What it enables

At minSdk 34 the platform APIs below exist on every supported device, so none
needs a version check, a fallback library or a second code path.

- **BiometricPrompt.** The framework `android.hardware.biometrics.BiometricPrompt`
  and its authenticator-strength constants (`BIOMETRIC_STRONG`,
  `DEVICE_CREDENTIAL`) are present. The app lock (`app_lock` feature) needs no
  legacy fingerprint path. `androidx.biometric` stays optional.
- **Photo picker.** The system photo picker (`ACTION_PICK_IMAGES`, or the
  `PickVisualMedia` contract) is built in, and Android 14 adds selected-photos
  access (`READ_MEDIA_VISUAL_USER_SELECTED`). Picking an image (avatar, cover)
  needs no storage permission and no Play services backport.
- **Foreground services (dataSync).** Android 14 makes a foreground service
  type mandatory and requires the matching permission
  (`FOREGROUND_SERVICE_DATA_SYNC`). Downloads and sync use one declared
  `dataSync` service, with no untyped variant for older devices. At targetSdk
  35 and above the system also caps `dataSync` services at six hours of runtime
  per 24 hours and calls `Service.onTimeout`. Long download queues therefore
  must stop cleanly on timeout and resume from a WorkManager job, which fits
  decision 3 of #331 (Rust owns orchestration; Android services only keep the
  process alive and schedule work).
- **Edge-to-edge.** At targetSdk 35 and above the app is drawn edge-to-edge
  and system bar insets must be handled; at targetSdk 36 the opt-out attribute
  no longer works. Compose screens use `enableEdgeToEdge()` and apply
  `WindowInsets` from the start. There is no legacy non-edge-to-edge layout.
- **Other behaviour at targetSdk 36.** Predictive back is on by default, and
  the app must not lock orientation or resizability on large screens (tablet
  layouts follow the Figma frames).

## Consequences

- **Reach.** Android 8 to 13 devices cannot install v1.0.0. This is accepted:
  a smaller test matrix, no API desugaring and no per-version branches are
  worth more here than those older devices. The Flutter build keeps its lower
  floor, so v0.x users on those devices stay on v0.x.
- **Testing.** CI and the emulator target API 34 (minimum) and API 36
  (target), the two levels that matter. Intermediate levels are not tested.
- **TLS and user CAs.** The spike in decision 9 of #331 must pass at minSdk
  (API 34) and the latest API, which these values define.
- **Upkeep.** Each targetSdk bump needs a review of that release's behaviour
  changes. minSdk never falls below 34 without a new record superseding this
  one.

## Alternatives considered

- **minSdk 26 (Android 8).** Widest reach, but needs notification-channel
  guards, an untyped foreground service path for pre-34 devices and a
  photo-picker backport or storage permission. Rejected: compat code in a
  codebase that values strictness.
- **minSdk 24 (today's Flutter default).** Same costs plus API desugaring.
- **minSdk 33.** Adds the photo picker but not mandatory foreground service
  types or selected-photos access.
- **targetSdk 35.** One release behind. Rejected: it would force a second
  bump, with its own behaviour review, soon after launch.
