package com.gatuno.features.home.components.organisms

import androidx.annotation.StringRes
import com.gatuno.core.ffi.HomeSection
import com.gatuno.core.ffi.HomeState
import com.gatuno.features.home.R

/** The three book rows, in page order. */
internal enum class HomeRow(
    @param:StringRes val title: Int,
) {
    ContinueReading(R.string.home_home_continue_reading_title),
    LatestUpdates(R.string.home_home_latest_updates_title),
    RecentlyAdded(R.string.home_home_recently_added_title),
    ;

    fun of(state: HomeState): HomeSection =
        when (this) {
            ContinueReading -> state.continueReading
            LatestUpdates -> state.latestUpdates
            RecentlyAdded -> state.recentlyAdded
        }
}
