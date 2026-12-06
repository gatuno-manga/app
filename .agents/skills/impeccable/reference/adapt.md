> **Additional context needed**: target platforms/devices and usage contexts.

Adapt an existing Compose design to a different context: another device class, window size, orientation, platform, or use case. The trap is treating adaptation as scaling. The job is rethinking the experience for the new context, inside the platform conventions of [android.md](android.md); read the target platform's reference first.

---

## Assess Adaptation Challenge

1. **Source context**: what was it designed for, and what assumptions did it make? (Phone-only? Portrait-only? One platform's idioms? Touch only?)
2. **Target context**:
   - **Device**: phone, tablet, foldable, desktop window
   - **Input**: touch, stylus, mouse and trackpad, hardware keyboard
   - **Orientation and window size**: portrait, landscape, split-screen, resizable window
   - **Connection**: fast, slow, offline
   - **Usage posture**: one-handed on the go vs two-handed at rest, glance vs focused reading
3. **What breaks**: navigation that does not fit, layouts that stretch instead of restructure, gestures or controls that do not exist there.

Adaptation is rethinking the experience for the new context, not scaling logical pixels.

## Adaptation Strategies

Drive structure from **window size classes** (compact, medium, expanded) computed with `BoxWithConstraints` or `currentWindowAdaptiveInfo()`, never from device-model checks. Keep one shared size-class helper rather than scattering magic widths across widgets.

### Phone (compact)

- Single column, vertical stacking, full-width components
- Bottom navigation bar (3-5 destinations); back via system Back / edge swipe
- Thumb-first: primary controls in the lower half; bottom sheets instead of dropdowns
- Progressive disclosure; primary content first, secondary behind tabs or expansion
- Tap targets 48x48dp minimum with spacing
- Body text never below the theme's `bodyMedium`; honor the system font scale (`sp`)

### Tablet and foldable (medium / expanded)

- **Restructure, don't stretch.** A scaled-up phone UI is the failure mode.
- Navigation changes shape: navigation bar becomes a `NavigationRail` (medium) or a permanent drawer (expanded)
- Use the width: list-detail panes, two or three column grids, popovers or side sheets where phones used full-screen sheets
- Cap content width on very wide windows with `Modifier.widthIn(max = ...)` and centering; do not stretch lines of text to full width
- Multitasking is a size, not an edge case: split-screen can hand a phone-width window to a tablet; size-class-driven layout handles it for free
- Foldables: react to posture and hinge via Jetpack WindowManager (`WindowInfoTracker`, `FoldingFeature`); test folded, unfolded, and tabletop

### Orientation

Landscape restructures (side-by-side panes, repositioned controls); never clip or letterbox. Lock orientation only when the task truly demands it, never to dodge a layout bug.

### Desktop (optional target)

- Multi-column layouts, persistent side navigation, multiple panels at once
- Hover is an optional enhancement (tooltips, hover state via `MutableInteractionSource` and `collectIsHoveredAsState()`), never required for function
- Hardware keyboard: `Modifier.onKeyEvent`, `focusProperties`/`focusGroup`, visible focus states
- Context menus, drag and drop, multi-select where useful
- Show more information upfront (denser tables, richer detail) than on phones

### Android to Android

Android is the only platform, so there is no cross-platform idiom to translate. Stay inside Material 3: follow [android.md](android.md) for navigation, Back, insets and motion on every device class, and carry the brand's expressive layer (palette intent, type accent, motion personality) through `MaterialTheme`.

## Implement Adaptations

- Reuse the atoms and molecules of `android-native/design-system` (once #586 lands) and make them adaptive, rather than forking per-size copies. Layout differences belong in the feature's screen composable, which picks the layout by size class; the ViewModel never knows the size.
- Respect `WindowInsets.safeDrawing` and `WindowInsets.ime` (keyboard) in every new configuration: notch, hinge, status bar, keyboard.
- Progressive enhancement: core content first, richer treatment as space grows. Avoid composing content only to hide it; build lazily (`LazyColumn`, conditional composition).
- Images: request the displayed dimensions from the image atom, not the largest asset.
- Touch feedback: ripples and pressed states (`Modifier.clickable` with the default indication); thumb-reachable controls.
- Keep the information architecture the same across contexts; change presentation, not where things live.
- Add Compose semantic tests at compact and expanded widths for adapted screens (`:testing`, Robolectric).

## Verify Adaptations

Emulators (`just emulator`) give breadth; hardware gives truth. Test on:
- At least one phone and one tablet (a cheap Android phone reveals performance you will never see on an emulator)
- Portrait and landscape, split-screen where supported, a resizable desktop window if desktop is a target
- Touch, plus keyboard and mouse where relevant
- Smallest supported width (about 320dp) and very wide windows
- Text scale 1.5-2.0, light and dark themes
- Slow network and offline

**Custom controls** (sliders, drag surfaces, scrollable control strips): a before/after slider can pass every size check and still refuse to drag inside a scroll view, so exercise each one in scope:
- **Primary gesture**: tap it and confirm it responds, then drag it; the drag must complete, not just start
- **Scroll across it**: a swipe along the scroll axis across the control scrolls the parent without activating it; a drag starting on the control along its axis moves the control, not the parent. Neither failure throws an error, so try both
- **Evidence**: say what produced it (a Compose semantic test with `performTouchInput { swipe... }`, emulator, physical device). Screenshots verify layout, never a gesture. Name what stayed untested; unreachable hardware is a reported gap, not a blocker

When the adaptation feels native to each context, hand off to `/impeccable polish` for the final pass.

**Avoid**:
- Ship a stretched phone layout on a tablet
- Port one platform's controls or navigation onto the other
- Hide core functionality on smaller devices (if it matters, make it work)
- Lock orientation to dodge a layout bug
- Branch on device model instead of window size class
- Different information architecture across contexts
- Assume desktop means a powerful device, or ignore touch on desktop
- Trust emulators alone (posture, gestures, and performance need hardware)

---

## Reference Material

### Adaptive layout patterns

- **Size classes**: choose thresholds where the design actually breaks (start narrow, widen until it fails, add a class there). Two or three classes usually suffice; define them once in a shared helper.
- **Navigation**: three stages: bottom navigation bar on compact, `NavigationRail` on medium, full drawer or sidebar with labels on expanded.
- **Tables to cards**: on compact, render rows as stacked cards; on expanded, a real data table.
- **Fluid values**: scale spacing or type smoothly between a min and max with `lerp` over the available width instead of hard steps, but keep text on `MaterialTheme.typography` roles.
- **Safe areas**: `WindowInsets.safeDrawing` for system insets (edge-to-edge); `Scaffold` content padding for bars; the IME inset for the keyboard, so verify long forms scroll.
- **Detect input, not just size**: a tablet may have a keyboard and a laptop a touchscreen. Branch on the input devices present (pointer, hardware keyboard via `LocalConfiguration`) for density and hover affordances, never on size alone; never rely on hover for function.
