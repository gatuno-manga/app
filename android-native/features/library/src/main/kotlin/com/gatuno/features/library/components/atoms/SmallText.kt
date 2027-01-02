package com.gatuno.features.library.components.atoms

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The quiet second line of a card or a row. */
@Composable
internal fun SmallText(
    text: String,
    modifier: Modifier = Modifier,
    maxLines: Int = Int.MAX_VALUE,
) {
    Text(
        text = text,
        modifier = modifier,
        style = MaterialTheme.typography.labelSmall,
        color = LocalGatunoColors.current.textSecondary,
        maxLines = maxLines,
        overflow = TextOverflow.Ellipsis,
    )
}
