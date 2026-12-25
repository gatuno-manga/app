package com.gatuno.features.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.SettingsEntry
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.SettingsHubRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.settings.components.organisms.HubActions
import com.gatuno.features.settings.components.organisms.SettingsList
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
    val actions = remember(navigator, opens) { HubActions(opens, navigator::open) }
    if (context.pane is PanePlacement.ListPane) {
        SettingsList(state, context.pane, actions)
    } else {
        // The bar takes the top inset, and the shell the side of its rail.
        Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End))) {
            AppTopBar(
                title = stringResource(R.string.settings_hub_title),
                back = BackAction(stringResource(DesignR.string.page_back), navigator::back),
            )
            SettingsList(state, context.pane, actions, Modifier.weight(1f))
        }
    }
}
