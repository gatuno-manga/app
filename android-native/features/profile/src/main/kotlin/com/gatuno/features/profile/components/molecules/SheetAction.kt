package com.gatuno.features.profile.components.molecules

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing

private val RowMinHeight = 56.dp
private val IconSize = 24.dp

/** One choice of a sheet (`App/Molecule/Livro/Ação rápida`): an icon and the text that names it. */
@Composable
internal fun SheetAction(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val ink = MaterialTheme.colorScheme.onBackground
    Row(
        modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = RowMinHeight)
            .padding(horizontal = GatunoSpacing.x2l, vertical = GatunoSpacing.sm),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // Decoration: the row is a button named by its text, and a description would be read twice.
        @Suppress("missing-semantics/error")
        Icon(icon, contentDescription = null, Modifier.size(IconSize), ink)
        Text(label, style = MaterialTheme.typography.labelLarge, color = ink)
    }
}
