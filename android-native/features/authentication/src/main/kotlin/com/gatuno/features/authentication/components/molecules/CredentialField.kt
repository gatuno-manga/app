package com.gatuno.features.authentication.components.molecules

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import com.gatuno.core.ffi.FormActivity
import com.gatuno.designsystem.components.atoms.AppTextField
import com.gatuno.designsystem.components.atoms.FieldMode
import com.gatuno.designsystem.components.atoms.TextFieldOptions

/** The text of a field and who is told a change. Not a data class: it would print a password. */
@Immutable
internal class FieldInput(
    val text: String,
    val onChange: (String) -> Unit,
)

/** What is under a field: its error, or its help while there is none. */
@Immutable
internal class FieldNote(
    val error: String?,
    val help: String? = null,
)

/** What a field is for: its label, its autofill hint (`AUTH-C7`) and the keyboard action. */
@Immutable
internal class FieldRole(
    val label: String,
    val autofill: ContentType,
    val key: FieldKey,
)

/** The action of the keyboard on a field. */
@Immutable
internal class FieldKey(
    val action: ImeAction,
    val onAction: () -> Unit,
)

/** An email or password field of the form. [mode] is [FormActivity.fieldMode] or [FormActivity.passwordMode]. */
@Composable
internal fun CredentialField(
    input: FieldInput,
    note: FieldNote,
    role: FieldRole,
    mode: FieldMode,
    modifier: Modifier = Modifier,
) {
    AppTextField(
        value = input.text,
        onValueChange = input.onChange,
        label = role.label,
        modifier = modifier.fillMaxWidth(),
        options =
            TextFieldOptions(
                errorText = note.error,
                helpText = note.help,
                keyboardType = KeyboardType.Email,
                imeAction = role.key.action,
                onImeAction = role.key.onAction,
                autofillType = role.autofill,
                mode = mode,
            ),
    )
}

/** The mode of the email field: it takes no input while a submit runs. */
internal fun FormActivity.fieldMode(): FieldMode =
    if (this == FormActivity.BUSY) FieldMode.Disabled else FieldMode.Enabled

/** The mode of a password field: masked, also while a submit runs. */
internal fun FormActivity.passwordMode(): FieldMode =
    if (this == FormActivity.BUSY) FieldMode.PasswordDisabled else FieldMode.Password
