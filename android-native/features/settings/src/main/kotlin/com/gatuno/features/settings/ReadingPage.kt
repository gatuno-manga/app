package com.gatuno.features.settings

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.organisms.ReadingAccessibilitySheet
import com.gatuno.designsystem.components.organisms.ReadingControls
import com.gatuno.designsystem.components.templates.SubPage
import com.gatuno.designsystem.components.templates.SubPageBar
import com.gatuno.designsystem.components.templates.SubPageColumn
import com.gatuno.designsystem.reading.shown
import com.gatuno.designsystem.setting.FailedWrite
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.ReadingRoute
import com.gatuno.featureapi.screen.screenViewModel

/**
 * The reading page of the settings (`SET-C4`): the reading theme and the values of the text reader,
 * and a sheet with those of its accessibility. The controls are those of the reader's own sheets.
 */
@Composable
internal fun ReadingPage(context: ScreenContext) {
    val viewModel = screenViewModel<ReadingRoute, ReadingViewModel>(context.core, ::ReadingViewModel)
    val state by viewModel.state.collectAsState()
    var sheetOpen by rememberSaveable { mutableStateOf(false) }
    val onPage = remember { SnackbarHostState() }
    val inSheet = remember { SnackbarHostState() }
    // The sheet covers the notices of the page.
    FailedWrite(viewModel.writes, stringResource(R.string.settings_save_error), if (sheetOpen) inSheet else onPage)
    val values = state.reader.shown()
    val title = stringResource(R.string.settings_settings_reading_section)
    SubPage(SubPageBar(title, title, context.navigator::back), context.pane, onPage) {
        SubPageColumn { ReadingControls(values, viewModel::change, { sheetOpen = true }) }
    }
    if (sheetOpen) ReadingAccessibilitySheet(values, inSheet, viewModel::change, { sheetOpen = false })
}
