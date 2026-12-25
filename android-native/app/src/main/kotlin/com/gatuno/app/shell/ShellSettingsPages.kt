package com.gatuno.app.shell

import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavDestination.Companion.hasRoute
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.Route
import com.gatuno.featureapi.route.SettingsHubRoute
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

/** Where the entry of the settings list saves the sub-page chosen in it. */
private const val CHOSEN_PAGE = "shell.settings.page"

/** The sub-page chosen in the settings list [entry] holds, or `null` when none was. */
internal fun chosenPage(entry: NavBackStackEntry): Route? =
    entry.savedStateHandle.get<String>(CHOSEN_PAGE)?.let(::routeFrom)

/** [chosenPage] of [entry], now and at each change. */
internal fun chosenPages(entry: NavBackStackEntry): Flow<Route?> =
    entry.savedStateHandle.getStateFlow<String?>(CHOSEN_PAGE, null).map { it?.let(::routeFrom) }

/**
 * `SET-R7`, from 840 dp: a sub-page opened from the settings list takes the place of the settings
 * pages on top of the tab, so back leaves settings for the tab it was opened from, also when those
 * pages were pushed below 840 dp. Below 840 dp it is pushed, and this is not called.
 *
 * The sub-page is no entry of its own but the choice saved in the entry of the list, so the list
 * keeps its scroll position and its ViewModel from one row to the next. The page already shown is
 * left as it is.
 */
internal fun ShellController.chooseSettingsPage(route: Route) {
    val tab = stacks.current()
    val pages = stacks.of(tab).drop(1).takeLastWhile(::isSettingsPage)
    if (pages.lastOrNull()?.let(::routeOf) == route) return
    val list = pages.firstOrNull()?.takeIf(::isSettingsList)
    repeat(if (list == null) pages.size else pages.size - 1) { tab.popBackStack() }
    if (list == null) tab.navigate(SettingsHubRoute)
    stacks
        .of(tab)
        .last()
        .savedStateHandle[CHOSEN_PAGE] = textOf(route)
}

private fun isSettingsList(entry: NavBackStackEntry): Boolean = entry.destination.hasRoute<SettingsHubRoute>()

private fun ShellController.isSettingsPage(entry: NavBackStackEntry): Boolean =
    isSettingsList(entry) ||
        routeOf(entry)?.let(DestinationCodec::toDestination)?.let(table::isSettingsDetail) == true
