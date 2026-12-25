package com.gatuno.features.settings.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.AboutIcons
import com.gatuno.designsystem.components.molecules.AppListItem
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.settings.R
import com.gatuno.features.settings.SOURCE_ADDRESS

/** The rows of the about page: the licences, the source and the diagnostics. */
@Composable
internal fun AboutSections(
    actions: AboutActions,
    modifier: Modifier = Modifier,
) {
    val licences =
        ListItemText(stringResource(R.string.settings_licences_title), stringResource(R.string.settings_licences_desc))
    val source = ListItemText(stringResource(R.string.settings_source_title), SOURCE_ADDRESS)
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        AppListItem(AboutIcons.Licences, licences, actions.onLicences)
        AppListItem(AboutIcons.Source, source, actions.onSource)
        DiagnosticsSection(actions.onLogs)
    }
}
