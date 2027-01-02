# Compose anti-pattern checklist

Replaces upstream's web-only slop detector (62 rules, CLI + hook). Run it by reading and grepping the feature module for the target, then run `just kotlin-lint` (detekt with the repo's custom `gatuno` rules and the compose-rules set, config in `android-native/config/detekt/detekt.yml`). Cite `file:line` for every finding. Findings a detekt rule enforces are marked **[detekt: RuleName]**; the rest are judgment calls for `critique` and `audit`.

## Theming and tokens
- Hardcoded `Color(0x...)` / `Color.Red` in composables instead of `MaterialTheme.colorScheme` or the Gatuno color extension of the theme **[detekt: HardcodedColor]**.
- Inline `TextStyle(fontSize = ..., fontWeight = ...)` instead of `MaterialTheme.typography` roles **[detekt, `just kotlin-typed-lint`: design/no-inline-text-style]**.
- Magic spacing numbers repeated across files instead of the shared spacing scale of the theme.
- Gradients, shadows or `RoundedCornerShape(n)` with arbitrary `n` that differs per composable; use `MaterialTheme.shapes`.
- Pure `Color.Black`/`Color.White` for surfaces or text instead of `surface`/`onSurface`; dark theme not checked.
- Decoration for its own sake: gradient text, glow shadows, glass blur, side-stripe card borders, identical card grids, emoji as icons.

## Accessibility
- Tap targets under 48x48dp **[detekt: SmallTapTarget]**. Prefer the atoms of `:design-system` (once #586 lands) and set a `contentDescription` on icon-only controls.
- `Modifier.clickable` or `combinedClickable` without a role and label, or a custom gesture without `semantics { }` **[detekt: MissingClickSemantics]**; `clickable` after padding or size shrinks the hit area **[detekt: ModifierClickableOrder]**.
- Icons and images without `contentDescription`; decorative images with `contentDescription = null`.
- Compound controls not merged with `Modifier.semantics(mergeDescendants = true)`; no heading, state or custom action semantics where TalkBack needs them.
- Text that breaks at font scale 1.5-2.0: fixed-height containers, `maxLines` clipping essential text, no `weight(1f)` in a `Row`.
- Contrast below 4.5:1 body / 3:1 large text and UI; meaning conveyed by color alone.
- Animation ignoring the system Remove animations setting.

## Layout and adaptivity
- Fixed `width`/`height` literals sized for one phone; no window size class handling for tablet; content not respecting `WindowInsets` (edge-to-edge) or the IME.
- `Column` of unbounded children without scroll, or a `LazyColumn` nested inside a vertically scrolling parent.
- Orientation or window-size changes untested (compact and expanded).

## Performance
- `Column` with `forEach` for long or dynamic lists instead of `LazyColumn`/`LazyVerticalGrid` with stable `key`s.
- Missing `remember` for objects and derived values created in composition **[detekt: RememberMissing, RememberContentMissing]**; `mutableStateOf` with primitives that autobox **[detekt: MutableStateAutoboxing]**; unstable collection parameters **[detekt: UnstableCollections]**; mutable parameters **[detekt: MutableParams, MutableStateParam]**.
- Network images without a size hint or placeholder (use the image atom of `:design-system`).
- State read too high so a small change recomposes a whole screen; heavy work inside composition instead of the ViewModel or Rust core; state read in composition when `derivedStateOf` or a deferred read (lambda modifier) would do.
- Lambdas that capture changing state inside restartable effects **[detekt: LambdaParameterInRestartableEffect]**.

## States, copy and i18n
- Missing loading, empty or error state; spinner where a skeleton fits. Rust returns typed error codes and Kotlin maps each to a string resource; never show the code.
- User-facing string literals in composables instead of string resources (`stringResource`, EN + PT).
- Vague copy ("Error", "Something went wrong" with no next step), em dashes, filler.

## Structure (atoms, theme, ViewModels)
- Raw Material composables (`Button`, `OutlinedTextField`, `IconButton`...) used outside the atoms **[detekt: RawMaterialWidgetOutsideAtoms]**; build the variant as an atom in `android-native/design-system` (once #586 lands) instead of inline.
- Reusable composable duplicated in a feature instead of living in `:design-system`; new component built where an atom exists.
- Public composables that emit content without a `modifier` parameter **[detekt: ModifierMissing, ModifierWithoutDefault, ModifierNaming, ModifierNotUsedAtRoot, ModifierReused]**, with more than four parameters **[detekt: ComposableParameterCount]**, with Boolean parameters **[detekt: NoBooleanParameter]**, or whose parameter order or trailing lambda breaks convention **[detekt: ComposableParamOrder, ContentTrailingLambda, LambdaParameterEventTrailing]**.
- Multiple emitters, composables returning values while emitting content, or misnamed composables **[detekt: MultipleEmitters, ContentEmitterReturningValues, ComposableNaming, ComposableAnnotationNaming]**.
- Material 2 imports **[detekt: Material2]**; only Material 3.
- Business logic, timers, retries, delays or mutable domain state in a `*ViewModel`; Rust owns orchestration **[detekt: NoDelayInViewModel, NoTimeoutInViewModel, NoRetryInViewModel, NoTimerInViewModel, NoInfiniteLoopInViewModel, NoMutableDomainStateInViewModel]**. Passing a ViewModel down instead of state and callbacks **[detekt: ViewModelForwarding, ViewModelInjection]**.
- New `CompositionLocal`s outside the allowlist **[detekt: CompositionLocalAllowlist, CompositionLocalNaming]**; public `@Preview`s **[detekt: PreviewPublic, PreviewAnnotationNaming]**.

## Scope notes
- Shared components found while auditing a screen are in scope; flag them as shared.
- Reports go in `docs/reports/`. Verify theme-level claims (for example snackbar contrast) in the theme of `:design-system` before citing them.
- Severity: use one rubric across critique and audit. P1 = blocks a task or fails WCAG AA; P2 = degrades the experience; P3 = polish.
