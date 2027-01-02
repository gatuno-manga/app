package com.gatuno.features.settings

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.templates.SubPage
import com.gatuno.designsystem.components.templates.SubPageBar
import com.gatuno.designsystem.components.templates.SubPageColumn
import com.gatuno.designsystem.setting.FailedWrite
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.AppearanceRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.settings.components.organisms.ThemeSection

/** The appearance page of the settings (`SET-C1`): a tap on a theme applies it to the whole app. */
@Composable
internal fun AppearancePage(context: ScreenContext) {
    val viewModel = screenViewModel<AppearanceRoute, AppearanceViewModel>(context.core, ::AppearanceViewModel)
    val state by viewModel.state.collectAsState()
    val notices = remember { SnackbarHostState() }
    FailedWrite(viewModel.writes, stringResource(R.string.settings_theme_save_error), notices)
    val title = stringResource(R.string.settings_hub_appearance)
    SubPage(SubPageBar(title, title, context.navigator::back), context.pane, notices) {
        SubPageColumn { ThemeSection(state.theme, viewModel::choose) }
    }
}
