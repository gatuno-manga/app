package com.gatuno.features.authentication.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import com.gatuno.core.ffi.MfaSettingsActivity
import com.gatuno.designsystem.components.ActionIcons
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.FieldMode
import com.gatuno.designsystem.components.molecules.FormMessage
import com.gatuno.designsystem.components.templates.SubPageColumn
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.GatunoTextStyles
import com.gatuno.featureapi.window.SecureWindow
import com.gatuno.features.authentication.MfaActions
import com.gatuno.features.authentication.MfaPage
import com.gatuno.features.authentication.R
import com.gatuno.features.authentication.SetupSecret
import com.gatuno.features.authentication.components.molecules.CodeField
import com.gatuno.features.authentication.components.molecules.CodeInput
import com.gatuno.features.authentication.components.molecules.CodeKind
import com.gatuno.features.authentication.components.molecules.SecretBox
import com.gatuno.features.authentication.components.templates.FormPart
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.features.authentication.components.templates.KeepSubmitInView
import com.gatuno.features.authentication.components.templates.ShowProblem
import com.gatuno.features.authentication.components.templates.formField
import com.gatuno.features.authentication.components.templates.formPart
import com.gatuno.features.authentication.fieldErrorRes
import com.gatuno.features.authentication.messageKind
import com.gatuno.features.authentication.needsAnotherCode
import com.gatuno.features.authentication.settingsFailureMessage
import com.gatuno.features.authentication.spelled
import com.gatuno.designsystem.R as DesignR

/** The set-up: [secret] goes to an authenticator app, and the first code of the app confirms it. */
@Composable
internal fun SetupSection(
    page: MfaPage,
    secret: SetupSecret?,
    input: CodeInput,
    actions: MfaActions,
    modifier: Modifier = Modifier,
) {
    val parts = remember { FormParts() }
    SecureWindow()
    KeepSubmitInView(parts, FormPart.Code)
    ShowProblem(parts, page.submit, page.setupProblem(), FormPart.Code.takeIf { page.state.needsAnotherCode() })
    SubPageColumn(modifier.onSizeChanged { parts.viewportHeight = it.height }) {
        SecretPart(secret, actions)
        CodeField(
            input = input,
            error = page.state.fieldErrorRes()?.let { stringResource(it) },
            kind = CodeKind.Totp,
            mode = if (page.state.activity == MfaSettingsActivity.IDLE) FieldMode.Enabled else FieldMode.Disabled,
            modifier =
                Modifier
                    .formField(
                        parts,
                        FormPart.Code,
                    ).onFocusChanged { parts.lastFieldFocused = it.isFocused },
        )
        SetupMessage(page, Modifier.formPart(parts, FormPart.Message))
        SetupButtons(page.state.activity, actions, Modifier.formPart(parts, FormPart.Submit))
    }
}

@Composable
private fun SecretPart(
    secret: SetupSecret?,
    actions: MfaActions,
) {
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
        Text(
            text = stringResource(R.string.authentication_mfa_setup_instructions),
            // The button that led here is gone, so a screen reader is told what took its place.
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            style = MaterialTheme.typography.bodyMedium,
        )
        if (secret != null) SecretText(secret)
        Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
            AppOutlinedButton(
                ButtonLabel(stringResource(R.string.authentication_mfa_open_authenticator), ActionIcons.OpenApp),
                actions.openAuthenticator,
                Modifier.fillMaxWidth(),
            )
            AppOutlinedButton(
                ButtonLabel(stringResource(R.string.authentication_mfa_copy_secret), ActionIcons.Copy),
                { secret?.let { actions.copy(it.text) } },
                Modifier.fillMaxWidth(),
            )
        }
    }
}

/** The secret in groups of four. A screen reader spells it, and a copy of the selection has no spaces. */
@Composable
private fun SecretText(secret: SetupSecret) {
    SecretBox(clean = { copied -> copied.filterNot(Char::isWhitespace) }) {
        Text(
            text = secret.grouped,
            modifier = Modifier.semantics { contentDescription = spelled(secret.text) },
            style = GatunoTextStyles.mono,
        )
    }
}

@Composable
private fun SetupMessage(
    page: MfaPage,
    modifier: Modifier = Modifier,
) {
    val failure = page.state.failure ?: return
    if (page.state.fieldErrorRes() != null) return
    FormMessage(settingsFailureMessage(failure, page.state.phase), modifier, failure.messageKind())
}

@Composable
private fun SetupButtons(
    activity: MfaSettingsActivity,
    actions: MfaActions,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        AppButton(
            label = ButtonLabel(stringResource(R.string.authentication_mfa_confirm_button)),
            onClick = actions.confirm,
            modifier = Modifier.fillMaxWidth(),
            state = activity.buttonFor(MfaSettingsActivity.CONFIRMING_SETUP),
        )
        AppTextButton(
            label = ButtonLabel(stringResource(DesignR.string.common_cancel)),
            onClick = actions.cancel,
            modifier = Modifier.fillMaxWidth(),
            // Never busy itself: while a code is confirmed there is no way back.
            state = activity.buttonFor(MfaSettingsActivity.LOADING),
        )
    }
}

private fun MfaPage.setupProblem(): FormPart? =
    when {
        state.fieldErrorRes() != null -> FormPart.Code
        state.failure != null -> FormPart.Message
        else -> null
    }
