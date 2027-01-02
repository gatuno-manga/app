package com.gatuno.features.applock

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.gatuno.designsystem.components.templates.SubPage
import com.gatuno.designsystem.components.templates.SubPageBar
import com.gatuno.designsystem.components.templates.SubPageColumn
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.AppLockRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.featureapi.window.SecureWindow
import com.gatuno.features.applock.components.organisms.AppLockActions
import com.gatuno.features.applock.components.organisms.AppLockForm
import com.gatuno.features.applock.components.organisms.tellsChoices

/** The app lock page of the settings (`LOCK-R2`, `LOCK-O1`). A switch moves when its value is stored. */
@Composable
internal fun AppLockSettingsPage(context: ScreenContext) {
    val viewModel = screenViewModel<AppLockRoute, AppLockViewModel>(context.core, ::AppLockViewModel)
    val state by viewModel.state.collectAsState()
    val secure by viewModel.secure.collectAsState(false)
    if (secure) SecureWindow()
    val notices = remember { SnackbarHostState() }
    val actions =
        remember(viewModel) { AppLockActions(viewModel::turnLock, viewModel::allow, viewModel::choose) }
    Refusals(viewModel, notices)
    // Only a page in front of the person counts: one in a hidden tab is composed too.
    val tells = state.tellsChoices
    LifecycleResumeEffect(tells) {
        if (tells) viewModel.noticeShown()
        onPauseOrDispose { }
    }
    OnLeave(viewModel::leave)
    val title = stringResource(R.string.app_lock_app_lock_title)
    SubPage(SubPageBar(title, title, context.navigator::back), context.pane, notices) {
        SubPageColumn { AppLockForm(state, actions) }
    }
}

/**
 * Says why a change was not made (`LOCK-C12`). A message cut short by a rotation, or by going to
 * another page and back, is said again.
 */
@Composable
private fun Refusals(
    viewModel: AppLockViewModel,
    notices: SnackbarHostState,
) {
    val refusal by viewModel.refusal.collectAsState()
    val resources = LocalResources.current
    LaunchedEffect(refusal, notices) {
        refusal?.let { refused ->
            refused.message?.let { notices.showSnackbar(resources.getString(it)) }
            viewModel.told(refused)
        }
    }
}
