package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextFieldColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import com.gatuno.designsystem.R
import com.gatuno.designsystem.theme.GatunoRadius

private const val CONTAINER_ALPHA = 0.5f

/** How a field takes input. [Password] masks the text and adds a show/hide toggle. */
enum class FieldMode {
    Enabled,
    Disabled,
    Password,
}

/** The optional parts of an [AppTextField]. */
@Immutable
data class TextFieldOptions(
    val hint: String? = null,
    /** Shown under the field, announced as its error, and draws the field in the error colour. */
    val errorText: String? = null,
    val leadingIcon: ImageVector? = null,
    val keyboardType: KeyboardType = KeyboardType.Text,
    val imeAction: ImeAction = ImeAction.Default,
    val onImeAction: (() -> Unit)? = null,
    val autofillType: ContentType? = null,
    val mode: FieldMode = FieldMode.Enabled,
)

/** A single-line text field. The caller owns [value]. */
@Composable
fun AppTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    options: TextFieldOptions = TextFieldOptions(),
) {
    var revealed by rememberSaveable { mutableStateOf(false) }
    val password = options.mode == FieldMode.Password
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.fieldSemantics(options),
        enabled = options.mode != FieldMode.Disabled,
        label = { Text(label) },
        placeholder = options.hint?.let { { Text(it) } },
        leadingIcon = options.leadingIcon?.let { { Icon(it, contentDescription = null) } },
        trailingIcon = if (password) ({ PasswordToggle(revealed) { revealed = !revealed } }) else null,
        supportingText = options.errorText?.let { { ErrorText(it) } },
        isError = options.errorText != null,
        singleLine = true,
        visualTransformation = if (password && !revealed) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = options.keyboardOptions(),
        keyboardActions = KeyboardActions(onAny = { options.onImeAction?.invoke() }),
        shape = RoundedCornerShape(GatunoRadius.md),
        colors = fieldColors(),
    )
}

/** The error under the field: a polite live region, so a screen reader announces it when it appears. */
@Composable
private fun ErrorText(text: String) {
    Text(text, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
}

private fun TextFieldOptions.keyboardOptions(): KeyboardOptions =
    KeyboardOptions(
        keyboardType =
            if (mode ==
                FieldMode.Password
            ) {
                KeyboardType.Password
            } else {
                keyboardType
            },
        imeAction = imeAction,
    )

private fun Modifier.fieldSemantics(options: TextFieldOptions): Modifier =
    semantics {
        options.autofillType?.let { contentType = it }
        options.errorText?.let { error(it) }
    }

@Composable
private fun PasswordToggle(
    revealed: Boolean,
    onToggle: () -> Unit,
) {
    val description = stringResource(if (revealed) R.string.common_hide_password else R.string.common_show_password)
    IconButton(onClick = onToggle) {
        Icon(if (revealed) EyeOffIcon else EyeIcon, contentDescription = description)
    }
}

@Composable
private fun fieldColors(): TextFieldColors {
    val container = MaterialTheme.colorScheme.surfaceContainerHighest.copy(alpha = CONTAINER_ALPHA)
    return OutlinedTextFieldDefaults.colors(
        focusedContainerColor = container,
        unfocusedContainerColor = container,
        disabledContainerColor = container,
        errorContainerColor = container,
    )
}
