package com.gatuno.features.browse

import com.gatuno.core.ffi.Browse
import com.gatuno.core.ffi.BrowseFocus
import com.gatuno.core.ffi.BrowseLaunch
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.core.ffi.BrowseScreen
import com.gatuno.featureapi.route.BrowseRoute
import com.gatuno.featureapi.route.BrowseSortRoute
import com.gatuno.featureapi.route.LaunchFocusRoute

/**
 * One value for every opening: the shell makes a new entry, and so a new object, for each launch
 * intent, so no object ever sees two.
 */
private const val ONLY_NONCE = 1uL

/** The books list of [route]: its launch intent, and the search text the screen saved. */
internal fun Browse.openAt(route: BrowseRoute): BrowseScreen {
    val screen = open(route.launch(), null)
    route.search?.let(screen::search)
    return screen
}

private fun BrowseRoute.launch(): BrowseLaunch? =
    if (focus == null && sort == null) {
        null
    } else {
        BrowseLaunch(ONLY_NONCE, focus?.toFocus(), sort?.toSort())
    }

private fun LaunchFocusRoute.toFocus(): BrowseFocus =
    when (this) {
        LaunchFocusRoute.SEARCH -> BrowseFocus.SEARCH
    }

private fun BrowseSortRoute.toSort(): BrowseListSort =
    when (this) {
        BrowseSortRoute.ADDED_NEWEST -> BrowseListSort.ADDED_NEWEST
        BrowseSortRoute.ADDED_OLDEST -> BrowseListSort.ADDED_OLDEST
        BrowseSortRoute.TITLE_ASCENDING -> BrowseListSort.TITLE_ASCENDING
        BrowseSortRoute.TITLE_DESCENDING -> BrowseListSort.TITLE_DESCENDING
        BrowseSortRoute.UPDATED_NEWEST -> BrowseListSort.UPDATED_NEWEST
        BrowseSortRoute.UPDATED_OLDEST -> BrowseListSort.UPDATED_OLDEST
        BrowseSortRoute.PUBLISHED_NEWEST -> BrowseListSort.PUBLISHED_NEWEST
        BrowseSortRoute.PUBLISHED_OLDEST -> BrowseListSort.PUBLISHED_OLDEST
    }

/** The field of the route that keeps this sort. */
internal fun BrowseListSort.toRoute(): BrowseSortRoute = BrowseSortRoute.entries.first { it.toSort() == this }
