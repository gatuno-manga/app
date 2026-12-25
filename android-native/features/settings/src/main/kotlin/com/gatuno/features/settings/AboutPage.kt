package com.gatuno.features.settings

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.templates.SubPage
import com.gatuno.designsystem.components.templates.SubPageBar
import com.gatuno.designsystem.components.templates.SubPageColumn
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.AboutRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.settings.components.organisms.DiagnosticsSection

/** The about page of the settings, with the log export (`SET-C14`). [handOver] is what it gives the logs to. */
@Composable
fun AboutPage(
    context: ScreenContext,
    handOver: LogHandOver = rememberLogHandOver(),
) {
    val viewModel = screenViewModel<AboutRoute, AboutViewModel>(context.core, ::AboutViewModel)
    val request by viewModel.request.collectAsState()
    val notices = remember { SnackbarHostState() }
    val resources = LocalResources.current
    LaunchedEffect(request, handOver) {
        when (val asked = request) {
            is LogRequest.Ready -> viewModel.answered(handOver.start(asked.action, asked.files))
            is LogRequest.Failed -> {
                notices.showSnackbar(resources.getString(asked.message))
                viewModel.answered(null)
            }
            LogRequest.Listing, LogRequest.None -> Unit
        }
    }
    val title = stringResource(R.string.settings_about_title)
    SubPage(SubPageBar(title, title, context.navigator::back), context.pane, notices) {
        SubPageColumn { DiagnosticsSection(viewModel::ask) }
    }
}
