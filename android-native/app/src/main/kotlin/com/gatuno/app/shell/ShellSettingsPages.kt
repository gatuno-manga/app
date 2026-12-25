package com.gatuno.app.shell

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.Route

/**
 * `SET-R7`, from 840 dp: a sub-page opened from the settings list takes the place of the settings
 * page on top of the tab, so back leaves settings for the tab it was opened from. Anywhere else
 * (the first page above a tab root) it is pushed, as below 840 dp.
 */
internal fun ShellController.replaceSettingsPage(route: Route) {
    val tab = stacks.current()
    val entries = stacks.of(tab)
    val topRoute = entries.lastOrNull()?.let(::routeOf)
    val shown = topRoute?.let(DestinationCodec::toDestination)
    val onSettings = shown != null && (shown == Destination.SettingsHub || table.isSettingsDetail(shown))
    if (entries.size > 1 && onSettings) {
        if (topRoute == route) return
        tab.popBackStack()
    }
    tab.navigate(route)
}
