package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.DISABLED_ALPHA
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val RowHeight = 56.dp
private val IconSize = 24.dp

/** What is under the label of a row: a [text], such as what the action reaches or why there is none. */
@Immutable
data class ActionNote(
    val text: String,
    val isAvailable: Boolean = true,
)

/** What an action does to data. */
enum class ActionTone {
    /** It can be undone. */
    Neutral,

    /** It deletes: the row is in the colour of an error. */
    Danger,
}

/**
 * `App/Molecule/Livro/Ação rápida`: a row of a sheet of actions, with an icon and a label, and a [note]
 * under it, which a screen reader hears as part of the row. With a note that it is not available it
 * takes no tap, and its icon and label are drawn at 38%.
 */
@Composable
fun BookActionRow(
    label: ButtonLabel,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    note: ActionNote? = null,
    tone: ActionTone = ActionTone.Neutral,
) {
    val isAvailable = note?.isAvailable != false
    val shade = Modifier.alpha(if (isAvailable) 1f else DISABLED_ALPHA)
    val color = if (tone == ActionTone.Danger) MaterialTheme.colorScheme.error else LocalContentColor.current
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = RowHeight)
                .clickable(enabled = isAvailable, role = Role.Button, onClick = onClick)
                .padding(horizontal = GatunoSpacing.x2l, vertical = GatunoSpacing.sm),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // Decoration: the row is a button named by its text, and a description would be read twice.
        @Suppress("missing-semantics/error")
        label.icon?.let { Icon(it, contentDescription = null, modifier = shade.size(IconSize), tint = color) }
        Column {
            Text(label.text, shade, color = color, style = MaterialTheme.typography.labelLarge)
            note?.let { Note(it.text) }
        }
    }
}

@Composable
private fun Note(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        modifier = modifier,
        style = MaterialTheme.typography.bodySmall,
        color = LocalGatunoColors.current.textSecondary,
    )
}
