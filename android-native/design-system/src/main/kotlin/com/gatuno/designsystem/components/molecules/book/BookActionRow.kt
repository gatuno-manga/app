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
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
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

/**
 * `App/Molecule/Livro/Ação rápida`: a row of the quick-actions sheet of a book, with an icon and a
 * label. With a reason why it is [unavailable] it takes no tap, its icon and label are drawn at 38%
 * and the reason is under the label, where a screen reader hears it once, as part of the row.
 */
@Composable
internal fun BookActionRow(
    label: ButtonLabel,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    unavailable: String? = null,
) {
    val shade = Modifier.alpha(if (unavailable == null) 1f else DISABLED_ALPHA)
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = RowHeight)
                .clickable(enabled = unavailable == null, role = Role.Button, onClick = onClick)
                .padding(horizontal = GatunoSpacing.x2l, vertical = GatunoSpacing.sm),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        label.icon?.let { Icon(it, contentDescription = null, modifier = shade.size(IconSize)) }
        Column {
            Text(label.text, shade, style = MaterialTheme.typography.labelLarge)
            unavailable?.let { Reason(it) }
        }
    }
}

@Composable
private fun Reason(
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
