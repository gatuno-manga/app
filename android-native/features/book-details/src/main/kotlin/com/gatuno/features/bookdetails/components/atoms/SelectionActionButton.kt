package com.gatuno.features.bookdetails.components.atoms

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing

private val MinSize = 56.dp
private val IconSize = 24.dp
private const val DISABLED = 0.38f

/** An action of the selection: its [icon] over its [label], in the colour of an error when it deletes. */
@Immutable
internal data class SelectionActionLook(
    val icon: ImageVector,
    val label: String,
    val deletes: Boolean = false,
)

/** A button of `App/Organism/Capítulos/Ações da seleção`, one item for a screen reader, named by its label. */
@Composable
internal fun SelectionActionButton(
    look: SelectionActionLook,
    enabled: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val color = if (look.deletes) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface
    Column(
        modifier =
            modifier
                .widthIn(min = MinSize)
                .heightIn(min = MinSize)
                .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
                .alpha(if (enabled) 1f else DISABLED)
                .padding(GatunoSpacing.xs),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs, Alignment.CenterVertically),
    ) {
        // Decoration: the column is a button named by its text, and a description would be read twice.
        @Suppress("missing-semantics/error")
        Icon(look.icon, contentDescription = null, Modifier.size(IconSize), color)
        Text(look.label, color = color, textAlign = TextAlign.Center, style = MaterialTheme.typography.labelSmall)
    }
}
