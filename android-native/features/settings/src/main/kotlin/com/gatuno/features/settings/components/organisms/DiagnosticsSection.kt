package com.gatuno.features.settings.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import com.gatuno.designsystem.components.ActionIcons
import com.gatuno.designsystem.components.molecules.AppListItem
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.settings.LogAction
import com.gatuno.features.settings.R
import com.gatuno.features.settings.components.molecules.SettingsNote

/**
 * The diagnostics of the about page: the logs go to the share sheet or open in another app
 * (`SET-C14`), and a note says what they hold.
 */
@Composable
internal fun DiagnosticsSection(
    onAction: (LogAction) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        Text(
            text = stringResource(R.string.settings_settings_diagnostics_section),
            // The rows say what they are, so a screen reader does not stop at the caption (`SET-A2`).
            modifier = Modifier.padding(top = GatunoSpacing.lg, bottom = GatunoSpacing.xs).clearAndSetSemantics {},
            style = MaterialTheme.typography.labelMedium,
            color = LocalGatunoColors.current.textSecondary,
        )
        AppListItem(ActionIcons.Export, shareText(), onClick = { onAction(LogAction.Share) })
        AppListItem(ActionIcons.File, openText(), onClick = { onAction(LogAction.Open) })
        SettingsNote(stringResource(R.string.settings_logs_contents), Modifier.padding(top = GatunoSpacing.sm))
    }
}

@Composable
private fun shareText() =
    ListItemText(
        stringResource(R.string.settings_settings_export_logs),
        stringResource(R.string.settings_settings_export_logs_desc),
    )

@Composable
private fun openText() =
    ListItemText(
        stringResource(R.string.settings_settings_open_logs),
        stringResource(R.string.settings_settings_open_logs_desc),
    )
