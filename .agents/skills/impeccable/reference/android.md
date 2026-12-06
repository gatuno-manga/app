# Android platform

For the Gatuno app (Kotlin, Jetpack Compose) running on Android hardware. Material 3 conformance is a choice made in code: use Material 3 composables, `MaterialTheme`, and theme the brand through them.

Material Design 3 governs structure, navigation, and interaction; brand expresses through Material's theming (`ColorScheme`, `Typography`, `Shapes`, motion) set up in the theme of `android-native/design-system` (once #586 lands). Android is the only platform: there is no iOS build, so there are no cross-platform idiom trade-offs to make.

## The Android slop test

Would a fluent Android user trust this app, or trip on off-spec components? The most common tell is an iOS app wearing Android's skin: bottom-only navigation copied from iPhone, a back arrow that ignores the system Back gesture, iOS-shaped switches and dialogs. Material 3 is the rulebook; follow its components and theme the brand through it.

## Layout and structure

- **Material navigation, matched to size.** `NavigationBar` (bottom, 3-5 destinations) on compact width; `NavigationRail` or a drawer on expanded width. Never ship a phone bottom bar untouched on a tablet (see [adapt.md](adapt.md)).
- **System Back always works.** Honor the predictive Back gesture and Back button (`BackHandler` / `PredictiveBackHandler`); never trap the user or hijack the gesture. Enable predictive back in the manifest (`android:enableOnBackInvokedCallback`).
- **Edge-to-edge with insets.** Call `enableEdgeToEdge()` and apply status bar, navigation bar, display cutout, and keyboard insets (`WindowInsets.safeDrawing`, `Modifier.windowInsetsPadding`, `Scaffold` content padding) so content never hides behind system bars or the keyboard; keep system bar icon contrast right.
- **`TopAppBar` for screen context**; pair with a `FloatingActionButton` when the screen has a single primary action.

## Touch targets and accessibility

- **48x48 dp minimum** for every tap target, with at least 8 dp between them (`Modifier.minimumInteractiveComponentSize()`).
- **TalkBack**: every interactive composable needs a clear label (`contentDescription`, `Modifier.semantics`), role, and state; logical traversal order; announce dynamic changes (`liveRegion`); group compound controls with `semantics(mergeDescendants = true)`. Test with TalkBack on, and with a large font scale. The behaviour to match is the accessibility rows of `docs/parity/<feature>.md`.
- Honor the system Remove animations setting (`ANIMATOR_DURATION_SCALE`) with a crossfade or instant cut.

## Typography

- **Material type scale.** Display, Headline, Title, Body, Label roles (large, medium, small each) via `MaterialTheme.typography`. Map text to roles; never hand-pick sizes per screen.
- **Roboto is the system face**; the brand face is themed in through the type scale, keeping body, labels, and controls legible and consistent.
- **Scaled with the system font-size setting.** Use `sp` for text; layouts must not clip or overlap at 1.3 to 2.0.

## Color and theming

- **Material 3 color roles** (`primary`, `onPrimary`, `surface`, `surfaceContainer*`, `secondaryContainer`, `outline`, `error`) from `MaterialTheme.colorScheme`. Roles resolve light and dark and contrast variants; hardcoded `Color(0x...)` breaks there.
- **Dynamic Color (Material You)** where it fits: derive the scheme from the user's wallpaper on Android 12+ (`dynamicLightColorScheme` / `dynamicDarkColorScheme`), with a static fallback scheme. The Gatuno themes in `.impeccable/design.json` are fixed palettes; check the brief before adding dynamic color.
- **Dark theme is a first-class scheme.** Design and test it; never a quick invert.
- **Tonal elevation.** Convey elevation through surface tint and `surfaceContainer` levels (plus shadow where appropriate); no arbitrary drop shadows.

## Components and motion

- **Material 3 components.** Filled, tonal, outlined, and text buttons, FAB, `Switch`, chips, `Snackbar`, bottom sheets, Material dialogs, navigation bar/rail/drawer. Prefer the atoms and molecules of `:design-system` that wrap them over raw composables (detekt `RawMaterialWidgetOutsideAtoms`).
- **One FAB, one primary action.** Never stack FABs or spend one on a secondary task.
- **Snackbars for transient feedback** (with an action when useful; no toast-style overlays); dialogs only for decisions that must interrupt.
- **Material motion patterns.** Container transform, shared-axis, fade-through, with standard easing and durations; honor reduced motion with a crossfade or instant cut.

## Verifying the build

- **Semantic tests are the automated evidence.** Compose UI tests run under Robolectric and assert on text, test tags and roles through `:testing` ([ADR 0003](../../../../docs/decisions/0003-compose-screenshot-tests.md)); screenshot tests are deferred until the first real screen.
- **Screenshots come from the emulator or a connected device.** Boot one with `just emulator` (inside `nix develop .#emulator`) and capture with `just screenshot <name>`, or `adb exec-out screencap -p > <path>` (pick a device with `adb -s <serial>` when several are attached). Capture every device class the app ships to: at least one phone and, when tablets are a target, one tablet.
- **Dark theme and font scale belong in the pass.** `adb shell cmd uimode night yes` flips the theme; `adb shell settings put system font_scale 1.3` (read the current values first with `adb shell cmd uimode night` and `adb shell settings get system font_scale`, and restore them after) catches the clipped labels a fixed layout hides. With several targets attached, pass `-s <serial>` to these too.
- **Emulators give breadth; gestures, refresh rates, and performance need hardware.** Profile a release-like (non-debuggable) build on a real device. Say which one produced the evidence.
