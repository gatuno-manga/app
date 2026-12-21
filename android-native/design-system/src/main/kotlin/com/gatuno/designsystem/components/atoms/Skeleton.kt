package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.LocalGatunoColors

private val TextLineWidth = 160.dp
private val TextLineHeight = 16.dp
private val TextLineMargin = 4.dp

/**
 * A loading placeholder bar. It never shows content and is left out of semantics: a caller that may
 * have the real value draws it instead.
 */
@Composable
private fun SkeletonBar(modifier: Modifier = Modifier) {
    Box(
        modifier =
            modifier
                .clearAndSetSemantics {}
                .background(LocalGatunoColors.current.text10, RoundedCornerShape(GatunoRadius.sm)),
    )
}

/** A block of the given size, such as a cover or a card. */
@Composable
fun SkeletonBlock(
    width: Dp,
    height: Dp,
    modifier: Modifier = Modifier,
) {
    SkeletonBar(modifier.size(width, height))
}

/** One line of text, 160 by 16 dp unless the caller sizes it, with a 4 dp margin above and below. */
@Composable
fun SkeletonTextLine(
    modifier: Modifier = Modifier,
    width: Dp = TextLineWidth,
    height: Dp = TextLineHeight,
) {
    SkeletonBar(modifier.padding(vertical = TextLineMargin).size(width, height))
}
