# 0001: minSdk 34 and targetSdk 36 for the v1.0.0 Android app

- Status: accepted
- Date: 2026-12-02
- Issue: #335 (part of #332 and #331)

## Context

Milestone v1.0.0 rewrites Gatuno as an Android-only app: a Rust core behind
UniFFI and Kotlin Jetpack Compose screens (decisions in #331). The Flutter app
takes both levels from the Flutter Gradle plugin (`flutter.minSdkVersion`,
`flutter.targetSdkVersion` in `android/app/build.gradle.kts`; with the pinned
Flutter 3.47.4, minSdk is 24 and targetSdk is 36), so neither value was chosen
on purpose. The new Gradle project has to pick them. Only minSdk moves; the
target level stays where it is.

minSdk sets which platform APIs the code can call without a version check or a
fallback library. targetSdk sets which Android behaviour changes the app must
honour. v1.0.0 drops iOS, so only Android reach is in question.

## Decision

- **minSdk 34** (Android 14).
- **targetSdk 36** (Android 16).
- **Policy:** raise targetSdk to the newest stable API before each Google Play
  target-API deadline, in its own change, after checking the behaviour changes
  of that release. minSdk only moves up, and only by a new decision record.

## What minSdk 34 enables

These APIs exist on every supported device, so none needs a version check.

- **BiometricPrompt.** The framework `android.hardware.biometrics.BiometricPrompt`
  is present, with the `BiometricManager.Authenticators` constants
  (`BIOMETRIC_STRONG`, `DEVICE_CREDENTIAL`, API 30). The app lock (`app_lock`
  feature) needs no legacy fingerprint path. The app uses the framework
  prompt (#430): `androidx.biometric` adds nothing at this level, and its
  prompt needs a `FragmentActivity`, which `MainActivity` is not.
- **Photo picker.** The system picker (`ACTION_PICK_IMAGES`, or the
  `PickVisualMedia` contract) is native from API 33, so it needs no Play
  services backport. API 34 adds selected-photos access
  (`READ_MEDIA_VISUAL_USER_SELECTED`). Picking an image (avatar, cover) needs
  no storage permission.
- **Runtime notification permission.** `POST_NOTIFICATIONS` (API 33) is always
  a runtime permission, so there is one notification-permission flow.

## What targetSdk 36 requires

These follow from the target level, not the minimum.

- **Foreground services (dataSync).** Since targetSdk 34 every foreground
  service declares a type and the matching permission
  (`FOREGROUND_SERVICE_DATA_SYNC`). From targetSdk 35 the system caps
  `dataSync` services at six hours of runtime per 24 hours and calls
  `Service.onTimeout`. A long download queue must stop cleanly on timeout. The
  cap counts a WorkManager worker running as a `dataSync` foreground service
  too, and once it is hit the app cannot start another `dataSync` service
  until the user brings it to the foreground. Work after the timeout therefore
  resumes as a non-foreground WorkManager job or when the user returns. User
  initiated data transfer jobs (API 34, exempt from the cap) are the
  alternative to evaluate for user-started downloads. This fits decision 3 of
  #331: Rust owns orchestration, and Android services only schedule work and
  keep the process alive.
- **Edge-to-edge.** From targetSdk 35 the app is drawn edge-to-edge and must
  handle system bar insets; at targetSdk 36 the opt-out attribute no longer
  works. Compose screens call `enableEdgeToEdge()` and apply `WindowInsets`
  from the start.
- **Other behaviour at targetSdk 36.** Predictive back is on by default. The
  system ignores orientation and resizability locks on large screens (sw600dp
  and up), so tablet layouts follow the Figma frames instead of a locked
  orientation.

## Consequences

- **Reach.** Android 7 to 13 devices (API 24 to 33) cannot install v1.0.0.
  This is accepted: a smaller test matrix, no API desugaring and one
  permission flow per feature are worth more here than those older devices.
  The Flutter build keeps its lower floor, so v0.x users on those devices stay
  on v0.x. The install-base share of those versions has not been measured for
  this record.
- **Testing.** CI and the emulator target API 34 (minimum) and API 36
  (target), the two levels that matter. Intermediate levels are not tested.
- **TLS and user CAs.** The spike in decision 9 of #331 must pass at minSdk
  (API 34) and the latest API, which these values define.
- **Upkeep.** Each targetSdk bump needs a review of that release's behaviour
  changes. minSdk never falls below 34 without a new record superseding this
  one.

## Alternatives considered

- **minSdk 26 (Android 8).** Widest reach, but needs `POST_NOTIFICATIONS`
  branches for devices below API 33, a photo-picker backport or a storage
  permission, and the pre-34 media permission flow. Rejected: compat code in a
  codebase that values strictness.
- **minSdk 24 (today's Flutter default).** Same costs plus API desugaring.
- **minSdk 33.** Keeps the native photo picker and the notification
  permission, and differs from 34 mainly in selected-photos access
  (`READ_MEDIA_VISUAL_USER_SELECTED`). Close call; 34 was chosen for a
  uniform baseline.
- **targetSdk 35.** One release behind the latest stable API. Rejected:
  Google Play requires updates to target a recent API level, so a build
  targeting 35 risks being unpublishable (check the current Play target-API
  requirement before release), and it would force a second bump, with its own
  behaviour review, soon after launch.
