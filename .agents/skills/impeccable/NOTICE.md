# NOTICE

These skills are derived from [Impeccable](https://github.com/pbakaus/impeccable) by Paul Bakaus, Copyright 2025 Paul Bakaus, licensed under the Apache License 2.0. The verbatim license text is in [LICENSE](LICENSE).

- Upstream version adapted: skill 4.8.0, engine v0.1.18 (npm `impeccable` 4.8.0), installed with `npx impeccable install --project --providers=gemini --no-hooks` on 2026-11-07.
- Upstream's own third-party notice is carried over below.
- This is a modified version, adapted for Kotlin and Jetpack Compose in gatuno-manga/app (first adapted from the web version for Flutter in issue #39, then re-adapted for Compose in issue #528). Files were changed; every file under `reference/` and `SKILL.md` was modified (the per-file list is the 'Changes from upstream' section below). Upstream copyright and license apply to the unmodified portions.

## Layout

One real copy lives in `.agents/skills/impeccable/`. `.claude/skills/impeccable` and `.gemini/skills/impeccable` are symlinks to `.agents/skills/impeccable`. On Windows the symlinks need `git config core.symlinks true` and developer mode; otherwise use `.agents/skills/impeccable` directly.

## Changes from upstream

Re-apply upstream updates by running the install in a scratch directory and diffing against these files; do not run `npx impeccable update` in place (it would overwrite the Compose adaptation).

**Removed (web-only or needs the upstream binary):**
- `scripts/` entirely: the `impeccable` CLI binary (context loader and the 62-rule slop detector for HTML/CSS), live-browser scripts, screenshot library, font index.
- `reference/live.md`, `live-setup.md`, `generate.md` (live browser variants), `hooks.md` (detector hook), `doctor.md`, `visualize.md`, `region-map.md`, `component-review.md` (image-generated comps), `craft.md` (deprecated alias), `degraded/`, `mode-persuade.md`, `mode-read.md`, `mode-operate.md` (needed `concept-seed`).
- Commands `live`, `generate`, `pin`, `hooks`, `doctor`.

**Replaced:**
- Slop detector -> `reference/compose-checklist.md` plus the detekt rules already enabled in `android-native/config/detekt/detekt.yml` (the custom `gatuno` rules and the compose-rules set; no rule was added or changed). The Flutter-era `reference/flutter-checklist.md` it replaced is gone.
- `audit.native.md` and `adapt.native.md` merged into `audit.md` and `adapt.md`.

**Adapted to Compose (every remaining file, issue #528):** `ThemeData`/`ColorScheme`/`TextTheme`/`ThemeExtension` -> `MaterialTheme` with `ColorScheme`, `Typography`, `Shapes` and the Gatuno theme extensions; widget tree and `Semantics` -> composables and `Modifier.semantics`; `MediaQuery`/`LayoutBuilder` -> window size classes and `WindowInsets`; frame build/raster performance -> recomposition, stable parameters and lazy lists; accessibility -> 48dp targets, font scale, TalkBack; motion -> Compose animation APIs; Atomic Design mapping in `SKILL.md` -> `android-native/design-system` plus feature modules; `flutter analyze`, goldens and hot reload -> `just kotlin-lint`, Compose semantic tests and the emulator; version `4.8.0-flutter.1` -> `4.8.0-compose.1`.

**Rewritten:** `reference/android.md` (Material 3 on Compose; the Flutter version was about the same app on Android hardware).

**Removed:** `reference/ios.md` (iOS is a non-goal) and `reference/flutter-checklist.md` (replaced by the Compose checklist below).

**Added:** `NOTICE.md`, `reference/compose-checklist.md`, `LICENSE` (verbatim upstream Apache-2.0 text) and `LICENSE-MIT` (verbatim ehmo license text).

## Third-party notices (carried over from upstream)

`reference/android.md` is derived (via upstream, then adapted to Compose here) from ehmo's `platform-design-skills` (Material Design 3 rules; the Apple Human Interface Guidelines half, `ios.md`, was removed).

- Original work: https://github.com/ehmo/platform-design-skills
- Original license: MIT (text in [LICENSE-MIT](LICENSE-MIT))
- Author: ehmo

