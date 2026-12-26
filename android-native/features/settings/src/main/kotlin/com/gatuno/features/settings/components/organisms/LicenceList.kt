package com.gatuno.features.settings.components.organisms

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.settings.Licence
import com.gatuno.features.settings.LicenceGroup
import com.gatuno.features.settings.Licences
import com.gatuno.features.settings.R
import com.gatuno.features.settings.components.molecules.LicenceRow
import com.gatuno.features.settings.components.templates.LazySubPageColumn

/** Every licence, each group under a heading a screen reader can jump to. */
@Composable
internal fun LicenceList(
    licences: Licences,
    onOpen: (Licence) -> Unit,
    modifier: Modifier = Modifier,
) {
    val groups = remember(licences) { licences.entries.groupBy(Licence::group) }
    LazySubPageColumn(modifier) {
        groups.forEach { (group, entries) ->
            item(contentType = "heading") { GroupHeading(group) }
            items(entries, contentType = { "row" }) { licence -> LicenceRow(licence, onClick = { onOpen(licence) }) }
        }
    }
}

@Composable
private fun GroupHeading(group: LicenceGroup) {
    Text(
        text = stringResource(titleOf(group)),
        modifier = Modifier.padding(top = GatunoSpacing.lg, bottom = GatunoSpacing.xs).semantics { heading() },
        color = LocalGatunoColors.current.textSecondary,
        style = MaterialTheme.typography.labelMedium,
    )
}

@StringRes
private fun titleOf(group: LicenceGroup): Int =
    when (group) {
        LicenceGroup.Assets -> R.string.settings_licences_group_assets
        LicenceGroup.Android -> R.string.settings_licences_group_android
        LicenceGroup.Rust -> R.string.settings_licences_group_rust
    }
