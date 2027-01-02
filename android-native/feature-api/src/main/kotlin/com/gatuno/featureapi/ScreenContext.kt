package com.gatuno.featureapi

import com.gatuno.core.ffi.Core

/**
 * What the host gives a [FeatureScreen]. It is one explicit argument, not a `CompositionLocal`,
 * so a test builds it with a fake `Core`.
 *
 * @property core the `Core` of the process, for the screen's ViewModel.
 * @property tabReselected the signal of the tab root; [TabReselected.None] elsewhere.
 * @property navigator how the screen opens another destination, reports a sign-in and goes back;
 * [Navigator.None] where there is no host.
 * @property pane where the host draws the screen (#594); [PanePlacement.Page] where there is no
 * list-detail layout.
 * @property holds where the page says that it holds the ways out of it, with [HoldPage] (#866).
 * @property relaunch how the screen restarts the app, when only a new process can do what it asks.
 */
data class ScreenContext(
    val core: Core,
    val tabReselected: TabReselected = TabReselected.None,
    val navigator: Navigator = Navigator.None,
    val pane: PanePlacement = PanePlacement.Page,
    val holds: PageHolds = PageHolds.None,
    val relaunch: AppRelaunch = AppRelaunch.None,
)
