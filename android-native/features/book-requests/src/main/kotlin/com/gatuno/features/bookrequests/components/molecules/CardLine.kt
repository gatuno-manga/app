package com.gatuno.features.bookrequests.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing

private val IconSize = 16.dp

/** How a line of a card looks: its text, its colour and the one of its icon. */
@Immutable
internal class LineLook(
    val text: TextStyle,
    val color: Color,
    val icon: Color,
)

/** An icon beside a text of the card, in line with the first line of it. The text says it all. */
@Composable
internal fun CardLine(
    icon: ImageVector,
    text: String,
    look: LineLook,
    modifier: Modifier = Modifier,
) {
    val firstLine = with(LocalDensity.current) { look.text.lineHeight.toDp() }
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        Box(Modifier.height(firstLine), contentAlignment = Alignment.Center) {
            Icon(icon, contentDescription = null, Modifier.size(IconSize), look.icon)
        }
        Text(text, style = look.text, color = look.color)
    }
}
