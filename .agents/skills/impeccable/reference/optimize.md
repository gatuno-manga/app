Performance is a feature. Identify the actual bottleneck for THIS interface, fix it, then measure. Don't optimize what isn't slow.

## Assess Performance Issues

1. **Measure current state** (always on a release-like, non-debuggable build on a real device; debug numbers are meaningless):
   - **Frame times**: frame duration in the Android Studio profiler or Perfetto (`JankStats` for field data); the budget is about 16 ms at 60 Hz, about 8 ms at 120 Hz
   - **Jank**: dropped frames during scroll, navigation transitions, and animations
   - **Startup**: time to first frame (Macrobenchmark `StartupTimingMetric`, or `adb shell am start -W`)
   - **Memory**: Android Studio memory profiler; bitmap memory, leaked collectors or listeners
   - **Recomposition**: which composables recompose and how often (Layout Inspector recomposition counts)
   - **Network**: request count, payload size, repeated fetches (the Rust client owns the network)
   - **App size**: `./gradlew :app:assembleRelease` and inspect the APK size (Android Studio APK Analyzer)

2. **Identify bottlenecks**:
   - What is slow? (Startup? Scroll? A specific interaction? An animation?)
   - Is it composition (too much recomposition), layout, draw, or work that belongs in the Rust core?
   - How bad is it, and who is affected (all devices, low-end Android only, slow networks)?

Measure before and after. Optimizing without measurement spends effort on things that do not matter.

## Optimization Strategy

### Composition Performance (main thread)

- **Stable parameters**: pass immutable types and `ImmutableList`/`@Immutable` classes so composables can skip (detekt `UnstableCollections`, `MutableParams`). Check the Compose compiler reports before assuming a composable is skippable.
- **Narrow recomposition scope**: split large composables into small ones so a change recomposes only its subtree. Read state as low as possible, and defer reads into lambdas (`Modifier.offset { }`, `graphicsLayer { }`) when the value changes every frame.
- **Keep composition pure and cheap**: no sorting, filtering, parsing, or object construction on every recomposition; `remember` it, `derivedStateOf` it, or precompute in the ViewModel or Rust core (detekt `RememberMissing`).
- **Heavy work off the main thread**: orchestration and heavy processing belong in the Rust core; Kotlin ViewModels hold presentation state only. Never block the main thread with `runBlocking`.
- **Debounce** expensive reactions (search as you type) in the Rust core, not with a delay in a ViewModel (detekt `NoDelayInViewModel`).

### Lists and Scrolling

- Use `LazyColumn` / `LazyVerticalGrid` for long or dynamic content; never a `Column` with `forEach` over many items.
- Never nest a lazy list inside a vertically scrolling parent; use one lazy container with multiple item types.
- Give items stable `key`s and a `contentType` when order or types change.
- Paginate (the Rust core owns pagination cursors); do not load thousands of items at once.

### Draw Performance

- **`graphicsLayer`** around frequently animating or independently updating content so it does not redraw the rest of the screen. Do not scatter it everywhere; each layer costs memory.
- **Avoid offscreen-layer effects over large areas** every frame: `alpha` with `CompositingStrategy.Offscreen`, `clip` with anti-aliased shapes on big subtrees, `blur`, large blurred shadows. Bound them to small regions or precompute.
- Prefer one `Box` with `background` over stacked containers when you need one thing.
- Reduce overdraw: remove fully hidden backgrounds and redundant stacked fills.
- Shader cost: AGSL shaders (Android 13+) can be expensive; verify first-run animations on real devices and keep a plain fallback.

### Animation Performance

- Animate with `animate*AsState`, `updateTransition`, and `Animatable`, reading the animated value in `graphicsLayer { }` or draw lambdas so only draw is invalidated, not composition.
- Prefer transform and opacity changes; avoid animating layout-driving properties (size, padding) across large trees every frame.
- Stop infinite animations for off-screen content; keep them scoped to a visible composition.
- Respect the system Remove animations setting: shorten or replace with a crossfade, never leave motion that blocks the task.
- Keep animations within the frame budget; check draw and layout, not just composition.

### Images and Assets

- Decode at display size: request the displayed dimensions from the image atom so thumbnails do not decode full-resolution bitmaps; every network image goes through the Rust client and the image atom of `android-native/design-system` (once #586 lands), with caching and a placeholder.
- Reserve space (fixed sizes or `aspectRatio`) so layout does not jump when images arrive.
- Prefetch above-the-fold images; lazy-load the rest.
- Use appropriately compressed assets (WebP; compress to the quality that is imperceptible), vector drawables for icons.
- Fonts: bundle only the weights and subsets in use (Inknut Antiqua through the theme typography); each extra weight adds size.

### Startup

- Do the minimum in `Application.onCreate` and the first `Activity`; defer non-critical initialization (prefetching, large caches) until after the first frame. The Rust `Core` is initialised headless, without an Activity.
- Avoid blocking splash work on the network; show a skeleton and fill in.
- Lazy-create ViewModels and heavy services; ship a Baseline Profile to cut cold start.

### Network and Data

- The Rust core owns all requests, caching, pagination and offline read-through; Kotlin never opens HTTP. Ask the core for only the needed fields and avoid duplicate in-flight requests by sharing one state stream.
- Cancel work when the screen's state object is closed (`onCleared`).
- Optimistic UI for fast-feeling writes, with rollback on failure.
- Adapt to slow connections: skeletons, progressive loading, offline support where it matters.

### Memory and Leaks

- Collect state with `collectAsStateWithLifecycle`; release resources in `DisposableEffect`; close the screen's Rust object in `onCleared`.
- Never hold a `Context`, `Activity` or composable lambda in a long-lived object.
- Watch bitmap memory on image-heavy screens.

### App Size

- Use APK Analyzer, remove unused dependencies and resources, enable R8 shrinking and resource shrinking, and split per ABI (the Rust libraries dominate the native size).

## Performance Monitoring

**Tools**:
- Android Studio profilers (CPU, memory, system trace), Perfetto, Layout Inspector with recomposition counts
- a release-like build profiled on a real device
- `just kotlin-lint` for the compose-rules performance checks (`RememberMissing`, `UnstableCollections`, `MutableStateAutoboxing`)
- Macrobenchmark and `JankStats` for regression checks
- Crash and performance reporting already wired into the app, if any

**Key metrics**: frame duration (average and worst frames), dropped-frame percentage, time to first frame, memory peak, app size, request count.

Measure on a real mid-range or low-end Android phone, not just a flagship or an emulator.

**Avoid**:
- Optimize without measuring (premature optimization)
- Profile a debuggable build
- Sacrifice accessibility for performance
- Break functionality while optimizing
- Wrap everything in `graphicsLayer` (memory cost)
- Lazy-load above-the-fold content
- Chase micro-optimizations while ignoring the biggest bottleneck
- Forget low-end devices and slow connections

## Verify Improvements

- **Before/after metrics**: compare frame times, dropped frames, and startup on a release-like build on the same device
- **Different devices**: low-end Android, not just a flagship
- **Slow connections**: throttle the network and test the experience
- **No regressions**: Compose semantic tests still pass (`just kotlin-test`); `just kotlin-lint` clean
- **User perception**: does it feel faster?

When the user-facing numbers move, hand off to `/impeccable polish` for the final pass.
