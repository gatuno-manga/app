package com.gatuno.features.authentication.components.organisms

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.FieldMode
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.authentication.MfaPage
import com.gatuno.features.authentication.R
import com.gatuno.features.authentication.components.molecules.CodeField
import com.gatuno.features.authentication.components.molecules.CodeInput
import com.gatuno.features.authentication.components.molecules.CodeKind
import com.gatuno.features.authentication.messageRes
import com.gatuno.designsystem.R as DesignR

/** Asks before a set-up replaces the authenticator: the server turns the second factor off when it starts. */
@Composable
internal fun ReconfigureDialog(
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val confirm = FormAction(stringResource(R.string.authentication_mfa_reconfigure_button), onConfirm)
    QuestionDialog(Question(confirm, AppTextButtonTone.Primary, onCancel), modifier) {
        DialogTitle(stringResource(R.string.authentication_mfa_reconfigure_title))
        Text(stringResource(R.string.authentication_mfa_reconfigure_warning))
    }
}

/**
 * Asks for a code before the second factor is turned off. A code that cannot be one is an error
 * here; what the server says of a sent one is on the page.
 */
@Composable
internal fun DisableDialog(
    page: MfaPage,
    input: CodeInput,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val confirm = FormAction(stringResource(R.string.authentication_mfa_disable_button), input.onSubmit)
    val focus = remember { FocusRequester() }
    QuestionDialog(Question(confirm, AppTextButtonTone.Danger, onCancel), modifier) {
        DialogTitle(stringResource(R.string.authentication_mfa_disable_title))
        Text(stringResource(R.string.authentication_mfa_disable_description))
        CodeField(
            input = input,
            error = page.state.codeError?.let { stringResource(it.messageRes()) },
            kind = CodeKind.TotpOrBackup,
            mode = FieldMode.Enabled,
            modifier = Modifier.focusRequester(focus),
        )
        LaunchedEffect(focus, page.submit) { focus.requestFocus() }
    }
}

/** Below this height there is no room for the dialog above the keyboard. */
private val ShortWindow = 480.dp

/** What a dialog asks: the action that says yes, in its tone, and the way out. */
private class Question(
    val confirm: FormAction,
    val tone: AppTextButtonTone,
    val onCancel: () -> Unit,
)

/**
 * `App/Organism/Diálogo/Confirmação`. The title scrolls with the rest: in a short window with the
 * keyboard open there is room for the field and the buttons only.
 */
@Composable
private fun QuestionDialog(
    question: Question,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val shape = RoundedCornerShape(GatunoRadius.xl)
    // Above the keyboard with its buttons where both fit. In a short window, such as a phone in
    // landscape, the system moves the dialog so that the field shows, and the keyboard sends.
    val tall = LocalWindowInfo.current.containerDpSize.height >= ShortWindow
    AlertDialog(
        onDismissRequest = question.onCancel,
        confirmButton = {
            AppTextButton(ButtonLabel(question.confirm.label), question.confirm.onClick, tone = question.tone)
        },
        modifier =
            (if (tall) modifier.imePadding() else modifier).border(
                1.dp,
                LocalGatunoColors.current.text10,
                shape,
            ),
        dismissButton = {
            AppTextButton(ButtonLabel(stringResource(DesignR.string.common_cancel)), question.onCancel)
        },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(GatunoSpacing.lg)) { content() }
        },
        shape = shape,
        containerColor = MaterialTheme.colorScheme.surface,
        properties = DialogProperties(decorFitsSystemWindows = !tall),
    )
}

@Composable
private fun DialogTitle(text: String) {
    Text(
        text = text,
        modifier = Modifier.semantics { heading() },
        style = MaterialTheme.typography.titleLarge,
        color = MaterialTheme.colorScheme.onBackground,
    )
}
