package com.gatuno.features.settings.components.molecules

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.settings.Licence

/** The height at font scale 1.0; the row grows with its text. */
private val RowMinHeight = 56.dp

/** A row of the list of licences: one button, read as the name, the version and the licence. */
@Composable
internal fun LicenceRow(
    licence: Licence,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier.fillMaxWidth()) {
        Column(
            Modifier
                .fillMaxWidth()
                .clickable(role = Role.Button, onClick = onClick)
                .heightIn(min = RowMinHeight)
                .padding(vertical = GatunoSpacing.sm),
        ) {
            Text(licence.name, style = MaterialTheme.typography.labelLarge)
            LicenceTerms(licence)
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
    }
}

/** The version of [licence], when it has one, and the name of its licence. */
@Composable
internal fun LicenceTerms(
    licence: Licence,
    modifier: Modifier = Modifier,
) {
    Text(
        text = listOf(licence.version, licence.licence).filter(String::isNotEmpty).joinToString(" · "),
        modifier = modifier,
        color = LocalGatunoColors.current.textSecondary,
        style = MaterialTheme.typography.bodySmall,
    )
}
