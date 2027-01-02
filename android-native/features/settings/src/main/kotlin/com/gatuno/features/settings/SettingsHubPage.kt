package com.gatuno.features.settings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.SettingsEntry
import com.gatuno.designsystem.components.molecules.Notices
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.setting.FailedWrite
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.SettingsHubRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.settings.components.organisms.HubActions
import com.gatuno.features.settings.components.organisms.SettingsList
import com.gatuno.features.settings.components.organisms.aboveGestures
import com.gatuno.designsystem.R as DesignR

/**
 * The settings list, "Profile and settings" (`SET-R1`), open to guests. As a page it has its own bar;
 * as the list of the two panes the shell draws the bar, and the row of the page beside it is selected.
 * [opens] is where each entry opens; a test passes its own.
 */
@Composable
internal fun SettingsHubPage(
    context: ScreenContext,
    opens: (SettingsEntry) -> Destination? = ::destinationOf,
) {
    val viewModel = screenViewModel<SettingsHubRoute, SettingsHubViewModel>(context.core, ::SettingsHubViewModel)
    val state by viewModel.state.collectAsState()
    val navigator = context.navigator
    val actions =
        remember(navigator, opens, viewModel) { HubActions(opens, navigator::open, viewModel::showSensitive) }
    val notices = remember { SnackbarHostState() }
    FailedWrite(viewModel.writes, stringResource(R.string.settings_save_error), notices)
    if (context.pane is PanePlacement.ListPane) {
        ListWithNotices(notices) { SettingsList(state, context.pane, actions) }
    } else {
        // The bar takes the top inset, and the shell the side of its rail.
        Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End))) {
            AppTopBar(
                title = stringResource(R.string.settings_hub_title),
                back = BackAction(stringResource(DesignR.string.page_back), navigator::back),
            )
            ListWithNotices(notices, Modifier.weight(1f)) { SettingsList(state, context.pane, actions) }
        }
    }
}

/** The notices show over the end of the list, which scrolls. */
@Composable
private fun ListWithNotices(
    notices: SnackbarHostState,
    modifier: Modifier = Modifier,
    list: @Composable () -> Unit,
) {
    Box(modifier.fillMaxSize()) {
        list()
        Notices(notices, Modifier.align(Alignment.BottomCenter).aboveGestures())
    }
}
