# 0003: Compose UI tests assert semantics; screenshot tests are deferred

- Status: accepted
- Date: 2026-12-03
- Issue: #359 (part of #357 and #331)

## Context

The native app needs a Compose test harness. Robolectric and `compose-ui-test`
are already in the version catalog (#348). The open question from #331 is
whether to add screenshot tests (Roborazzi) on top of semantic tests.

## Decision

- **Semantic tests only for now.** UI tests render a composable with
  `createComposeRule` under Robolectric and assert on text, test tags and
  roles. `:testing` holds the shared helpers (`stringRes`, `setContentWithNavHost`)
  and `FeatureNavigationTest` in `:feature-api` is the sample to copy.
- **Roborazzi is deferred, not rejected.** No plugin, library or baseline image
  is added.

## Why

- Every screen is a placeholder (`PlaceholderScreen`), so a golden image would
  record nothing worth guarding and be rewritten by the first real screen.
- Robolectric is pinned to SDK 34 because the dev shell runs JDK 17. Rendering
  differs across SDK, JDK and font setups, so goldens need that environment
  pinned the same way locally and in CI before they can be trusted.
- Baselines are binary files that churn on every visual change and need a home
  (git, LFS or an artifact), plus a record/verify step in CI. That is cost with
  no screen to pay it back.
- Figma stays the visual source of truth, and a pull request for a screen change
  attaches a screenshot (CONTRIBUTING.md).

## Revisit when

The first real screen lands (the first feature that replaces its
`PlaceholderFeature`). Then decide on Roborazzi with a concrete screen, a
pinned JDK for rendering and a place for the baselines.
