package com.gatuno.features.authentication.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.authentication.R
import com.gatuno.features.authentication.SignInForm
import com.gatuno.features.authentication.components.molecules.CredentialField
import com.gatuno.features.authentication.components.molecules.FieldKey
import com.gatuno.features.authentication.components.molecules.FieldNote
import com.gatuno.features.authentication.components.molecules.FieldRole
import com.gatuno.features.authentication.components.molecules.fieldMode
import com.gatuno.features.authentication.components.molecules.passwordMode
import com.gatuno.features.authentication.components.templates.FormPart
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.features.authentication.components.templates.formField
import com.gatuno.features.authentication.messageRes

/** The email of an account that exists; it is also its user name (`AUTH-C7`). */
internal val KnownEmail: ContentType = ContentType.EmailAddress + ContentType.Username

/** The email and the password; the keyboard of the last one submits. */
@Composable
internal fun SignInFields(
    form: SignInForm,
    typed: SignInTyped,
    onSubmit: () -> Unit,
    parts: FormParts,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
        CredentialField(
            typed.email,
            FieldNote(form.emailError?.let { stringResource(it.messageRes()) }),
            emailRole(KnownEmail) { parts.focus(FormPart.Password) },
            form.activity.fieldMode(),
            Modifier.formField(parts, FormPart.Email),
        )
        CredentialField(
            typed.password,
            FieldNote(form.passwordError?.let { stringResource(it.messageRes()) }),
            FieldRole(
                label = stringResource(R.string.authentication_auth_password_label),
                autofill = ContentType.Password,
                key = FieldKey(ImeAction.Done, onSubmit),
            ),
            form.activity.passwordMode(),
            Modifier.formField(parts, FormPart.Password).onFocusChanged { parts.lastFieldFocused = it.isFocused },
        )
    }
}

/** The role of the email field; its keyboard action goes on to the password. */
@Composable
internal fun emailRole(
    autofill: ContentType,
    onNext: () -> Unit,
): FieldRole =
    FieldRole(stringResource(R.string.authentication_auth_email_label), autofill, FieldKey(ImeAction.Next, onNext))
