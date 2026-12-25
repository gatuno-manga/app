package com.gatuno.features.home.components.molecules

import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp

/** The panel of `Core/Organism/Home/Destaque`: Platform=Mobile and Platform=Tablet. */
internal enum class FeaturedPanelStyle(
    val cover: DpSize,
    val texts: Dp,
    val descriptionLines: Int,
) {
    /** The cover over the centred texts. */
    Stacked(cover = DpSize(150.dp, 225.dp), texts = 310.dp, descriptionLines = 4),

    /** The cover beside the texts. */
    Beside(cover = DpSize(160.dp, 240.dp), texts = 380.dp, descriptionLines = 3),
}
