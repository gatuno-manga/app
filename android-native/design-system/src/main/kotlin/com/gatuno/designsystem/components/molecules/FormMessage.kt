package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.AlertCircleIcon
import com.gatuno.designsystem.components.CloudOffIcon
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val IconSize = 20.dp
private val BorderWidth = 1.dp

/** What a [FormMessage] is about; it picks the icon. */
enum class FormMessageKind {
    /** The request was answered with a failure. */
    Error,

    /** The server could not be reached. */
    Unreachable,
}

/**
 * The failure of a form that belongs to none of its fields (`mensagem do formulário · erro`), drawn
 * between the fields and the submit button. It is a polite live region and one node to a screen
 * reader; the icon repeats what the text says, so it has no description.
 */
@Composable
fun FormMessage(
    text: String,
    modifier: Modifier = Modifier,
    kind: FormMessageKind = FormMessageKind.Error,
) {
    val colors = LocalGatunoColors.current
    val shape = RoundedCornerShape(GatunoRadius.md)
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .background(colors.danger10, shape)
                .border(BorderWidth, colors.danger40, shape)
                .padding(GatunoSpacing.md)
                .semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = if (kind == FormMessageKind.Unreachable) CloudOffIcon else AlertCircleIcon,
            contentDescription = null,
            modifier = Modifier.size(IconSize),
            tint = MaterialTheme.colorScheme.error,
        )
        Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onBackground)
    }
}
