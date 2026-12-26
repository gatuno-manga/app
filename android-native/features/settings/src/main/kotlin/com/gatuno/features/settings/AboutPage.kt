package com.gatuno.features.settings

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.templates.SubPage
import com.gatuno.designsystem.components.templates.SubPageBar
import com.gatuno.designsystem.components.templates.SubPageColumn
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.AboutRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.settings.components.molecules.AppIdentity
import com.gatuno.features.settings.components.organisms.AboutActions
import com.gatuno.features.settings.components.organisms.AboutSections

/**
 * The about page of the settings (`SET-C14`): the version, the licences, the source and the log
 * export. [tools] is what it reaches outside itself. The licences open in its place.
 */
@Composable
fun AboutPage(
    context: ScreenContext,
    tools: AboutTools = rememberAboutTools(),
) {
    var licences by rememberSaveable { mutableStateOf(false) }
    // Keeps where the page was scrolled to while the licences are open.
    rememberSaveableStateHolder().SaveableStateProvider(licences) {
        if (licences) {
            LicencesPage(tools.licences, context.pane, onBack = { licences = false })
        } else {
            AboutContent(context, tools, onLicences = { licences = true })
        }
    }
}

@Composable
private fun AboutContent(
    context: ScreenContext,
    tools: AboutTools,
    onLicences: () -> Unit,
) {
    val viewModel = screenViewModel<AboutRoute, AboutViewModel>(context.core, ::AboutViewModel)
    val notices = remember { SnackbarHostState() }
    val app = LocalContext.current
    val version = remember(app) { appVersion(app) }
    LogRequests(viewModel, tools.logs, notices)
    val title = stringResource(R.string.settings_about_title)
    val actions =
        AboutActions(
            onLicences = onLicences,
            onSource = { if (!tools.openSource()) viewModel.answered(R.string.settings_source_no_browser) },
            onLogs = viewModel::ask,
        )
    SubPage(SubPageBar(title, title, context.navigator::back), context.pane, notices) {
        SubPageColumn {
            AppIdentity(version)
            AboutSections(actions)
        }
    }
}

/** Does what the ViewModel asks for, and says why when nothing opened. */
@Composable
private fun LogRequests(
    viewModel: AboutViewModel,
    handOver: LogHandOver,
    notices: SnackbarHostState,
) {
    val request by viewModel.request.collectAsState()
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
}
