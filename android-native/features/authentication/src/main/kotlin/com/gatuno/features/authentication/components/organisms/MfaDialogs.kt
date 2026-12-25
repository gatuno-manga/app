package com.gatuno.features.authentication.components.organisms

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.layout.onSizeChanged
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
import com.gatuno.features.authentication.components.templates.FormPart
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.features.authentication.components.templates.KeepSubmitInView
import com.gatuno.features.authentication.components.templates.ShowProblem
import com.gatuno.features.authentication.components.templates.formField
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
    val parts = remember { FormParts() }
    QuestionDialog(Question(confirm, AppTextButtonTone.Primary, onCancel, parts), modifier) {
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
    val parts = remember { FormParts() }
    QuestionDialog(Question(confirm, AppTextButtonTone.Danger, onCancel, parts), modifier) {
        DisableQuestion(page, input, parts)
    }
}

/** What the disable dialog asks. The field takes the focus, and again with an error, and is kept in view. */
@Composable
internal fun ColumnScope.DisableQuestion(
    page: MfaPage,
    input: CodeInput,
    parts: FormParts,
) {
    KeepSubmitInView(parts, FormPart.Code)
    ShowProblem(parts, page.submit, FormPart.Code.takeIf { page.state.codeError != null })
    LaunchedEffect(parts) { parts.focus(FormPart.Code) }
    DialogTitle(stringResource(R.string.authentication_mfa_disable_title))
    Text(stringResource(R.string.authentication_mfa_disable_description))
    CodeField(
        input = input,
        error = page.state.codeError?.let { stringResource(it.messageRes()) },
        kind = CodeKind.TotpOrBackup,
        mode = FieldMode.Enabled,
        modifier = Modifier.formField(parts, FormPart.Code).onFocusChanged { parts.lastFieldFocused = it.isFocused },
    )
}

/** Below this height the buttons of a dialog do not fit above the keyboard with its field. */
private val ShortWindow = 480.dp

/** What a dialog asks: the action that says yes, in its tone, and the way out. [parts] is told the height left. */
internal data class Question(
    val confirm: FormAction,
    val tone: AppTextButtonTone,
    val onCancel: () -> Unit,
    val parts: FormParts,
)

/**
 * `App/Organism/Diálogo/Confirmação`, above the keyboard. The title scrolls with the content. In a
 * short window, such as a phone in landscape, the keyboard leaves room for one field, so the buttons
 * scroll too: they would take the room of the field otherwise.
 */
@Composable
private fun QuestionDialog(
    question: Question,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(GatunoRadius.xl)
    val short = LocalWindowInfo.current.containerDpSize.height < ShortWindow
    AlertDialog(
        onDismissRequest = question.onCancel,
        confirmButton = { if (!short) ConfirmButton(question) },
        modifier = modifier.imePadding().border(1.dp, LocalGatunoColors.current.text10, shape),
        dismissButton = { if (!short) CancelButton(question) },
        text = {
            QuestionBody(question.parts) {
                content()
                if (short) ScrolledButtons(question)
            }
        },
        shape = shape,
        containerColor = MaterialTheme.colorScheme.surface,
        // The dialog makes room for the keyboard itself.
        properties = DialogProperties(decorFitsSystemWindows = false),
    )
}

@Composable
internal fun QuestionBody(
    parts: FormParts,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier.onSizeChanged { parts.viewportHeight = it.height }.verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        content = content,
    )
}

@Composable
internal fun ColumnScope.ScrolledButtons(question: Question) {
    Row(Modifier.align(Alignment.End)) {
        CancelButton(question)
        ConfirmButton(question)
    }
}

@Composable
private fun ConfirmButton(question: Question) =
    AppTextButton(ButtonLabel(question.confirm.label), question.confirm.onClick, tone = question.tone)

@Composable
private fun CancelButton(question: Question) =
    AppTextButton(ButtonLabel(stringResource(DesignR.string.common_cancel)), question.onCancel)

@Composable
private fun DialogTitle(text: String) {
    Text(
        text = text,
        modifier = Modifier.semantics { heading() },
        style = MaterialTheme.typography.titleLarge,
        color = MaterialTheme.colorScheme.onBackground,
    )
}
