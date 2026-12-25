package com.gatuno.features.settings.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.NoteIcons
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val IconSize = 20.dp

/** A permanent note under a group of settings. It is a text a screen reader stops at; the icon is not. */
@Composable
internal fun SettingsNote(
    text: String,
    modifier: Modifier = Modifier,
) {
    val color = LocalGatunoColors.current.textSecondary
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        Icon(NoteIcons.Info, contentDescription = null, modifier = Modifier.size(IconSize), tint = color)
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = color)
    }
}
