package com.gatuno.featureapi

import com.gatuno.core.ffi.Core

/**
 * What the host gives a [FeatureScreen]. It is one explicit argument, not a `CompositionLocal`,
 * so a test builds it with a fake `Core`, and the navigator of #398 joins it as a new field
 * without changing the screen signature again.
 *
 * @property core the `Core` of the process, for the screen's ViewModel.
 * @property tabReselected the signal of the tab root; [TabReselected.None] elsewhere.
 */
data class ScreenContext(
    val core: Core,
    val tabReselected: TabReselected = TabReselected.None,
)
