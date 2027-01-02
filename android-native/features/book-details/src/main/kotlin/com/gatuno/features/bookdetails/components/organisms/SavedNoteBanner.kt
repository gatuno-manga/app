package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.molecules.BannerVisibility
import com.gatuno.designsystem.components.molecules.OfflineBanner
import com.gatuno.designsystem.components.molecules.SavedBanner
import com.gatuno.features.bookdetails.SavedNote

/** The banner under the page that [note] asks for; [bottom] is the room it takes while it shows. */
@Composable
internal fun SavedNoteBanner(
    note: SavedNote,
    bottom: Dp,
) {
    OfflineBanner(visibilityOf(note, SavedNote.Offline), roomOf(note, SavedNote.Offline, bottom))
    SavedBanner(visibilityOf(note, SavedNote.Limited), roomOf(note, SavedNote.Limited, bottom))
}

private fun visibilityOf(
    note: SavedNote,
    of: SavedNote,
): BannerVisibility = if (note == of) BannerVisibility.Visible else BannerVisibility.Hidden

private fun roomOf(
    note: SavedNote,
    of: SavedNote,
    bottom: Dp,
): Modifier = Modifier.padding(bottom = if (note == of) bottom else 0.dp)
