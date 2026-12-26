package com.gatuno.features.authentication.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import com.gatuno.core.ffi.MfaSettingsActivity
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.core.ffi.MfaSettingsState
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.AppOutlinedButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.molecules.FormMessage
import com.gatuno.designsystem.components.templates.SubPageColumn
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.authentication.MfaActions
import com.gatuno.features.authentication.MfaPage
import com.gatuno.features.authentication.R
import com.gatuno.features.authentication.components.templates.FormPart
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.features.authentication.components.templates.ShowProblem
import com.gatuno.features.authentication.components.templates.formPart
import com.gatuno.features.authentication.messageKind
import com.gatuno.features.authentication.settingsFailureMessage

/** Whether the second factor is on, what failed last, and what can be done about it. */
@Composable
internal fun StatusSection(
    page: MfaPage,
    actions: MfaActions,
    modifier: Modifier = Modifier,
) {
    val parts = remember { FormParts() }
    val state = page.state
    ShowProblem(parts, page.submit, FormPart.Message.takeIf { state.failure != null })
    SubPageColumn(modifier.onSizeChanged { parts.viewportHeight = it.height }) {
        StatusTexts(state.phase)
        state.failure?.let {
            FormMessage(
                settingsFailureMessage(it, state.phase),
                Modifier.formPart(parts, FormPart.Message),
                it.messageKind(),
            )
        }
        StatusButtons(state, actions, Modifier.formPart(parts, FormPart.Submit))
    }
}

@Composable
private fun StatusButtons(
    state: MfaSettingsState,
    actions: MfaActions,
    modifier: Modifier = Modifier,
) {
    if (state.phase is MfaSettingsPhase.Enabled) {
        EnabledButtons(state.activity, actions, modifier)
    } else {
        AppButton(
            label = ButtonLabel(stringResource(R.string.authentication_mfa_enable_button)),
            onClick = actions.setUp,
            modifier = modifier.fillMaxWidth(),
            state = state.activity.buttonFor(MfaSettingsActivity.STARTING_SETUP),
        )
    }
}

@Composable
private fun StatusTexts(phase: MfaSettingsPhase) {
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        if (phase is MfaSettingsPhase.Enabled) {
            StatusLine(stringResource(R.string.authentication_mfa_status_enabled))
            Text(
                text = codesLeft(phase.backupCodesLeft.toInt()),
                style = MaterialTheme.typography.bodyMedium,
                color = LocalGatunoColors.current.textSecondary,
            )
        } else {
            StatusLine(stringResource(R.string.authentication_mfa_status_disabled))
        }
    }
}

/** A heading (`SET-G5`) that is announced when it changes. */
@Composable
private fun StatusLine(text: String) {
    Text(
        text = text,
        modifier =
            Modifier.semantics {
                heading()
                liveRegion = LiveRegionMode.Polite
            },
        style = MaterialTheme.typography.titleMedium,
    )
}

@Composable
private fun codesLeft(count: Int): String =
    if (count == 0) {
        stringResource(R.string.authentication_mfa_backup_codes_none)
    } else {
        pluralStringResource(R.plurals.authentication_mfa_backup_codes_left, count, count)
    }

/** Neither is the primary button: both are rare, and each asks first. */
@Composable
private fun EnabledButtons(
    activity: MfaSettingsActivity,
    actions: MfaActions,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md)) {
        AppOutlinedButton(
            label = ButtonLabel(stringResource(R.string.authentication_mfa_reconfigure_button)),
            onClick = actions.askToReconfigure,
            modifier = Modifier.fillMaxWidth(),
            state = activity.buttonFor(MfaSettingsActivity.STARTING_SETUP),
        )
        AppOutlinedButton(
            label = ButtonLabel(stringResource(R.string.authentication_mfa_disable_button)),
            onClick = actions.askToDisable,
            modifier = Modifier.fillMaxWidth(),
            tone = AppOutlinedButtonTone.Danger,
            state = activity.buttonFor(MfaSettingsActivity.DISABLING),
        )
    }
}

/** The state of the button that starts [own]: busy with it, and off while something else runs. */
internal fun MfaSettingsActivity.buttonFor(own: MfaSettingsActivity): ButtonState =
    when (this) {
        MfaSettingsActivity.IDLE -> ButtonState.Enabled
        own -> ButtonState.Loading
        else -> ButtonState.Disabled
    }
