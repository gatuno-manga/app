package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.ImageIcon
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.theme.GatunoSpacing

private val IconSize = 32.dp

/**
 * A page of a chapter that did not load: a glyph, [message] and one button to try again. It takes
 * plain strings and sizes itself to them, so a larger font makes it taller and cuts nothing.
 */
@Composable
fun PageFailedView(
    message: String,
    actionLabel: String,
    onAction: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier.padding(GatunoSpacing.lg),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(ImageIcon, contentDescription = null, modifier = Modifier.size(IconSize))
        Text(message, style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.Center)
        AppOutlinedButton(ButtonLabel(actionLabel), onAction)
    }
}
