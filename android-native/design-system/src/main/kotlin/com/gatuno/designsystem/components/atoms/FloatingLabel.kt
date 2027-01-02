package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp

internal class FloatingLabel(
    val room: Modifier,
    val label: @Composable () -> Unit,
)

/**
 * A floating label sits half over the top border, and the field leaves room for half of one line of it
 * only. One that wraps, as at a large font scale, would run into what is above the field, such as the
 * error of the field before it (#975): the field takes that room too.
 */
@Composable
internal fun floatingLabel(
    text: String,
    empty: Boolean,
): FloatingLabel {
    var focused by remember { mutableStateOf(false) }
    var height by remember { mutableIntStateOf(0) }
    // The room the field leaves over its border, as OutlinedTextField counts it.
    val line = MaterialTheme.typography.bodySmall.lineHeight
    val above =
        with(LocalDensity.current) {
            if (focused || !empty) (height.toDp() / 2 - line.toDp() / 2).coerceAtLeast(0.dp) else 0.dp
        }
    return FloatingLabel(Modifier.onFocusChanged { focused = it.hasFocus }.padding(top = above)) {
        Text(text, onTextLayout = { height = it.size.height })
    }
}
