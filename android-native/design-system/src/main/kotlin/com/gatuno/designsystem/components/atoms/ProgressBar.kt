package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.LocalGatunoColors

private val ThinBar = 4.dp

/** A bar with the part [done] filled, from 0 to 1, in [color]. */
@Composable
fun ProgressBar(
    done: Float,
    color: Color,
    modifier: Modifier = Modifier,
) {
    val track = LocalGatunoColors.current.text10
    val mirrored = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(
        modifier
            .fillMaxWidth()
            .height(ThinBar)
            .semantics { progressBarRangeInfo = ProgressBarRangeInfo(done, 0f..1f) },
    ) {
        val round = CornerRadius(size.height / 2)
        val filled = Size(size.width * done, size.height)
        drawRoundRect(track, cornerRadius = round)
        drawRoundRect(color, Offset(if (mirrored) size.width - filled.width else 0f, 0f), filled, round)
    }
}
