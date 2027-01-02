package com.gatuno.features.settings

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.Destination
import com.gatuno.designsystem.components.ListIcons
import com.gatuno.designsystem.components.molecules.AppListItem
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.designsystem.components.templates.SubPage
import com.gatuno.designsystem.components.templates.SubPageBar
import com.gatuno.designsystem.components.templates.SubPageColumn
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.DownloadRulesRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.settings.components.organisms.DownloadRulesForm

/**
 * The download rules page (`SET-C8`, `SET-R2`): the network each book type downloads over. The
 * ViewModel is the one of its back-stack entry.
 */
@Composable
internal fun DownloadRulesPage(context: ScreenContext) {
    val viewModel = screenViewModel<DownloadRulesRoute, DownloadRulesViewModel>(context.core, ::DownloadRulesViewModel)
    val state by viewModel.state.collectAsState()
    val notices = remember { SnackbarHostState() }
    FailedSaves(state.failedSaves, viewModel, notices)
    val heading = stringResource(R.string.settings_settings_download_network)
    val bar = SubPageBar(stringResource(R.string.settings_settings_download_title), heading, context.navigator::back)
    SubPage(bar, context.pane, notices) {
        SubPageColumn {
            // In a pane the frame draws the heading.
            DownloadRulesForm(state, heading.takeIf { context.pane == PanePlacement.Page }, viewModel::choose)
            AppListItem(
                icon = ListIcons.Download,
                text =
                    ListItemText(
                        title = stringResource(R.string.settings_settings_downloads_all),
                        description = stringResource(R.string.settings_settings_downloads_all_description),
                    ),
                onClick = { context.navigator.open(Destination.Library) },
            )
        }
    }
}

/**
 * Says that a choice was not saved. Another failure while the message shows starts it again, so it is
 * announced again. One cut short by a rotation or by leaving the page shows when the page is back.
 */
@Composable
private fun FailedSaves(
    failures: UInt,
    viewModel: DownloadRulesViewModel,
    notices: SnackbarHostState,
) {
    val message = stringResource(R.string.settings_settings_download_save_error)
    LaunchedEffect(failures) {
        if (failures > viewModel.toldFailures) {
            notices.showSnackbar(message)
            viewModel.told(failures)
        }
    }
}
