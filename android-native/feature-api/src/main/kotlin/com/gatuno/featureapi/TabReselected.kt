package com.gatuno.featureapi

/**
 * The "tab reselected" signal (`HOME-C15`): the host raises [count] each time the selected tab
 * is tapped again. The screen of a tab root reacts to a change of it, for example with
 * `LaunchedEffect(signal.count)`, and decides what to do (scroll to the top).
 */
@JvmInline
value class TabReselected(
    val count: Int,
) {
    companion object {
        /** What the host passes to every screen that is not the root of a tab. */
        val None = TabReselected(0)
    }
}
