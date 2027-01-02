package com.gatuno.features.authentication

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.core.ffi.MfaSettingsState
import com.gatuno.designsystem.components.atoms.LoadingIndicator
import com.gatuno.designsystem.components.atoms.LoadingSize
import com.gatuno.designsystem.components.templates.SubPage
import com.gatuno.designsystem.components.templates.SubPageBar
import com.gatuno.designsystem.components.templates.SubPageCentre
import com.gatuno.featureapi.HoldPage
import com.gatuno.featureapi.Relaunch
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.MfaSettingsRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.authentication.components.molecules.CodeInput
import com.gatuno.features.authentication.components.organisms.BackupCodesSection
import com.gatuno.features.authentication.components.organisms.DisableDialog
import com.gatuno.features.authentication.components.organisms.ReconfigureDialog
import com.gatuno.features.authentication.components.organisms.SetupSection
import com.gatuno.features.authentication.components.organisms.StatusSection
import com.gatuno.features.authentication.components.organisms.UnavailableSection

/**
 * The MFA page of the settings (`SET-C11`): the status, the set-up, the backup codes and the two
 * questions. [apps] is what it opens and shares with.
 */
@Composable
fun MfaSettingsScreen(
    context: ScreenContext,
    apps: OtherApps = rememberOtherApps(),
) {
    val viewModel = screenViewModel<MfaSettingsRoute, MfaSettingsViewModel>(context.core, ::MfaSettingsViewModel)
    val page by viewModel.page.collectAsState()
    val around = rememberMfaSurroundings(apps)
    val actions = remember(viewModel, around) { viewModel.actions(around) }
    val input = CodeInput(viewModel.code, page.question.submit(actions), actions.type)
    val held = page.state.heldBecause()?.let { why -> { actions.sayWhyHeld(why) } }
    val instead = actions.insteadOfBack(page.state)
    // What a notice said is over when the page changes.
    LaunchedEffect(page.state.phase, page.state.activity) { around.quiet() }
    BackHandler(enabled = instead != null) { instead?.invoke() }
    // After the one above: a page that holds comes first.
    HoldPage(context.holds, held)
    SubPage(barOf(page.state, held ?: instead ?: context.navigator::back), context.pane, around.notices) {
        val restart = { context.relaunch.relaunch(Relaunch.SAME_PLACE) }
        MfaPhase(page, MfaShown(viewModel.secret, viewModel.backupCodes, restart), input, actions)
    }
    MfaQuestions(page, input, actions)
}

/** What the keyboard of the one code field that shows sends. */
private fun MfaQuestion?.submit(actions: MfaActions): () -> Unit =
    when (this) {
        MfaQuestion.Reconfigure -> actions.reconfigure
        MfaQuestion.Disable -> actions.disable
        null -> actions.confirm
    }

/** With the backup codes there is no arrow, and their title is the one heading of the pane. */
@Composable
private fun barOf(
    state: MfaSettingsState,
    onBack: () -> Unit,
): SubPageBar {
    val title = stringResource(R.string.authentication_mfa_title)
    val leaves = state.phase != MfaSettingsPhase.BackupCodes
    return SubPageBar(title, title.takeIf { leaves }, onBack.takeIf { leaves })
}

/** The secrets the page shows now. Not a data class: it would hand them to a `toString()`. */
@Immutable
private class MfaShown(
    val secret: SetupSecret?,
    val codes: BackupCodeList?,
    val restart: () -> Unit,
)

@Composable
private fun MfaPhase(
    page: MfaPage,
    shown: MfaShown,
    input: CodeInput,
    actions: MfaActions,
) {
    when (page.state.phase) {
        MfaSettingsPhase.Loading -> SubPageCentre { LoadingIndicator(LoadingSize.Large) }
        MfaSettingsPhase.Unavailable -> UnavailableSection(page.state, actions.retry, shown.restart)
        MfaSettingsPhase.Disabled, is MfaSettingsPhase.Enabled -> StatusSection(page, actions)
        MfaSettingsPhase.Setup -> SetupSection(page, shown.secret, input, actions)
        MfaSettingsPhase.BackupCodes -> BackupCodesSection(page, shown.codes, actions)
    }
}

@Composable
private fun MfaQuestions(
    page: MfaPage,
    input: CodeInput,
    actions: MfaActions,
) {
    when (page.question) {
        MfaQuestion.Reconfigure -> ReconfigureDialog(page, input, actions.dismiss)
        MfaQuestion.Disable -> DisableDialog(page, input, actions.dismiss)
        null -> Unit
    }
}
