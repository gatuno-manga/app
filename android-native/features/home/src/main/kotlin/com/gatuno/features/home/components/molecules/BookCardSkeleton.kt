package com.gatuno.features.home.components.molecules

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.SkeletonBlock
import com.gatuno.designsystem.components.atoms.SkeletonTextLine
import com.gatuno.designsystem.components.molecules.book.BookMetrics
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing

/** The two-line title area of the grid card at font scale 100. */
private val TitleArea = 34.dp
private const val TITLE_SHARE = 0.7f

/** `Core/Molecule/Livro/Card` State=Skeleton: the grid card of the same [width] before its book is known. */
@Composable
internal fun BookCardSkeleton(
    width: Dp,
    modifier: Modifier = Modifier,
) {
    Column(modifier.width(width)) {
        SkeletonBlock(
            width = width,
            height = width / BookMetrics.COVER_ASPECT_RATIO,
            modifier = Modifier.clip(RoundedCornerShape(GatunoRadius.lg)),
        )
        Spacer(Modifier.height(GatunoSpacing.sm))
        Column(Modifier.height(TitleArea)) { SkeletonTextLine(width = width * TITLE_SHARE) }
    }
}
