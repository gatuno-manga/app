package com.gatuno.features.authentication.components.molecules

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.authentication.SecretClipboard

/**
 * A bordered box whose text can be selected. What is copied from it is marked as sensitive, after
 * [clean] took out what is there only for reading.
 */
@Composable
internal fun SecretBox(
    modifier: Modifier = Modifier,
    clean: (String) -> String = { it },
    content: @Composable () -> Unit,
) {
    val system = LocalClipboard.current
    val cleaned by rememberUpdatedState(clean)
    val clipboard = remember(system) { SecretClipboard(system) { cleaned(it) } }
    Box(
        modifier
            .fillMaxWidth()
            .border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(GatunoRadius.md))
            .padding(GatunoSpacing.md),
    ) {
        CompositionLocalProvider(LocalClipboard provides clipboard) { SelectionContainer(content = content) }
    }
}
