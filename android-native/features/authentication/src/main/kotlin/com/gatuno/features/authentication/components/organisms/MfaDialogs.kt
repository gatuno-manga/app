package com.gatuno.features.authentication.components.organisms

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.FieldMode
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

/**
 * Asks for a code before the authenticator is replaced, and says that the second factor goes off for
 * it. The errors are told as in [DisableDialog].
 */
@Composable
internal fun ReconfigureDialog(
    page: MfaPage,
    input: CodeInput,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val confirm = FormAction(stringResource(R.string.authentication_mfa_reconfigure_button), input.onSubmit)
    val parts = remember { FormParts() }
    QuestionDialog(Question(confirm, AppTextButtonTone.Primary, onCancel, parts), modifier) {
        ReconfigureQuestion(page, input, parts)
    }
}

/** What the reconfigure dialog asks. */
@Composable
internal fun ColumnScope.ReconfigureQuestion(
    page: MfaPage,
    input: CodeInput,
    parts: FormParts,
) {
    DialogTitle(stringResource(R.string.authentication_mfa_reconfigure_title))
    Text(stringResource(R.string.authentication_mfa_reconfigure_warning))
    QuestionCode(page, input, parts)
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

/** What the disable dialog asks. */
@Composable
internal fun ColumnScope.DisableQuestion(
    page: MfaPage,
    input: CodeInput,
    parts: FormParts,
) {
    DialogTitle(stringResource(R.string.authentication_mfa_disable_title))
    QuestionCode(page, input, parts)
}

/** The code a question needs. The field takes the focus, and again with an error, and is kept in view. */
@Composable
private fun ColumnScope.QuestionCode(
    page: MfaPage,
    input: CodeInput,
    parts: FormParts,
) {
    KeepSubmitInView(parts, FormPart.Code)
    ShowProblem(parts, page.submit, FormPart.Code.takeIf { page.state.codeError != null })
    LaunchedEffect(parts) { parts.focus(FormPart.Code) }
    Text(stringResource(R.string.authentication_mfa_code_needed))
    CodeField(
        input = input,
        error = page.state.codeError?.let { stringResource(it.messageRes()) },
        kind = CodeKind.TotpOrBackup,
        mode = FieldMode.Enabled,
        modifier = Modifier.formField(parts, FormPart.Code).onFocusChanged { parts.lastFieldFocused = it.isFocused },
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
