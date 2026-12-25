package com.gatuno.features.authentication.components.organisms

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import com.gatuno.core.ffi.FormActivity
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.authentication.AccountStage
import com.gatuno.features.authentication.R
import com.gatuno.features.authentication.SignUpForm
import com.gatuno.features.authentication.components.molecules.CredentialField
import com.gatuno.features.authentication.components.molecules.FieldInput
import com.gatuno.features.authentication.components.molecules.FieldKey
import com.gatuno.features.authentication.components.molecules.FieldNote
import com.gatuno.features.authentication.components.molecules.FieldRole
import com.gatuno.features.authentication.components.molecules.fieldMode
import com.gatuno.features.authentication.components.molecules.passwordMode
import com.gatuno.features.authentication.components.templates.FormPart
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.features.authentication.components.templates.formField
import com.gatuno.features.authentication.messageRes

/** The email of an account to create; it becomes its user name (`AUTH-C7`). */
internal val NewEmail: ContentType = ContentType.EmailAddress + ContentType.NewUsername

/** The email, the new password with its rule and its repetition; the keyboard of the last one submits. */
@Composable
internal fun SignUpFields(
    form: SignUpForm,
    typed: SignUpTyped,
    onSubmit: () -> Unit,
    parts: FormParts,
    modifier: Modifier = Modifier,
) {
    // Nothing more to type once the account exists.
    val activity = if (form.account == AccountStage.Created) FormActivity.BUSY else form.activity
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
        CredentialField(
            typed.email,
            FieldNote(form.emailError?.let { stringResource(it.messageRes()) }),
            emailRole(NewEmail) { parts.focus(FormPart.Password) },
            activity.fieldMode(),
            Modifier.formField(parts, FormPart.Email),
        )
        NewPassword(form, typed.password, activity, parts)
        CredentialField(
            typed.confirmation,
            FieldNote(form.confirmationError?.let { stringResource(it.messageRes()) }),
            newPasswordRole(R.string.authentication_auth_confirm_password_label, FieldKey(ImeAction.Done, onSubmit)),
            activity.passwordMode(),
            Modifier.formField(parts, FormPart.Confirmation).onFocusChanged { parts.lastFieldFocused = it.isFocused },
        )
    }
}

/** The new password: the rule is under it until an error takes its place. */
@Composable
private fun NewPassword(
    form: SignUpForm,
    input: FieldInput,
    activity: FormActivity,
    parts: FormParts,
) {
    val toConfirmation = FieldKey(ImeAction.Next) { parts.focus(FormPart.Confirmation) }
    CredentialField(
        input,
        FieldNote(
            error = form.passwordError?.let { stringResource(it.messageRes()) },
            help = stringResource(R.string.authentication_auth_password_rule),
        ),
        newPasswordRole(R.string.authentication_auth_password_label, toConfirmation),
        activity.passwordMode(),
        Modifier.formField(parts, FormPart.Password),
    )
}

@Composable
private fun newPasswordRole(
    @StringRes label: Int,
    key: FieldKey,
): FieldRole = FieldRole(stringResource(label), ContentType.NewPassword, key)
