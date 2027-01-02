package com.gatuno.features.bookdetails.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val Pill = RoundedCornerShape(GatunoRadius.pill)
private val TagPaddingVertical = 6.dp
private val StatusPaddingHorizontal = 10.dp
private val StatusPaddingVertical = 3.dp

/**
 * `Core/Atom/Tag`: a word about the book, such as its type or a tag. It is not a button. The frames
 * draw the sensitive tags in lilac, but the core does not say which ones are, so every tag is neutral.
 */
@Composable
internal fun BookTag(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        modifier =
            modifier
                .pill(LocalGatunoColors.current.hover, MaterialTheme.colorScheme.outline)
                .padding(horizontal = GatunoSpacing.md, vertical = TagPaddingVertical),
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurface,
    )
}

/** Whether the server still works on a chapter, or gave up on it. */
internal enum class StatusTone { Working, Broken }

/** `Core/Atom/Capítulo/Status`: why a chapter cannot be opened, in a word. */
@Composable
internal fun StatusTag(
    text: String,
    tone: StatusTone,
    modifier: Modifier = Modifier,
) {
    val colors = LocalGatunoColors.current
    val tint =
        when (tone) {
            StatusTone.Working -> Modifier.pill(colors.primary15, colors.primary40)
            StatusTone.Broken -> Modifier.pill(colors.danger15, colors.danger40)
        }
    Text(
        text = text,
        modifier =
            modifier.then(tint).padding(horizontal = StatusPaddingHorizontal, vertical = StatusPaddingVertical),
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.onSurface,
    )
}

private fun Modifier.pill(
    fill: Color,
    border: Color,
): Modifier = background(fill, Pill).border(1.dp, border, Pill)
