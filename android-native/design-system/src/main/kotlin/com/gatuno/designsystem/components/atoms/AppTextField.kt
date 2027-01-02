package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalTextStyle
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.VisualTransformation
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.AlertCircleIcon
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing

private const val CONTAINER_ALPHA = 0.5f

/**
 * How a field takes input. [Password] masks the text and adds a show/hide toggle;
 * [PasswordDisabled] is that field while it takes no input, and it is masked whatever the toggle says.
 */
enum class FieldMode {
    Enabled,
    Disabled,
    Password,
    PasswordDisabled,
    ;

    internal val isPassword: Boolean get() = this == Password || this == PasswordDisabled
    internal val isEnabled: Boolean get() = this == Enabled || this == Password
}

/** The optional parts of an [AppTextField]. */
@Immutable
data class TextFieldOptions(
    val hint: String? = null,
    /** Shown under the field, announced as its error, and draws the field in the error colour. */
    val errorText: String? = null,
    /** Shown under the field, such as the rule of a password, until an [errorText] takes its place. */
    val helpText: String? = null,
    val leadingIcon: ImageVector? = null,
    val keyboardType: KeyboardType = KeyboardType.Text,
    val imeAction: ImeAction = ImeAction.Default,
    val onImeAction: (() -> Unit)? = null,
    val autofillType: ContentType? = null,
    val mode: FieldMode = FieldMode.Enabled,
    /** How many lines the field grows to before its text scrolls; with 1 it takes no line break. */
    val maxLines: Int = 1,
)

/** A text field, of one line unless the options say more. The caller owns [value]. */
@Composable
fun AppTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    options: TextFieldOptions = TextFieldOptions(),
) {
    var revealed by rememberSaveable { mutableStateOf(false) }
    val masked = options.mode.isPassword && !(revealed && options.mode.isEnabled)
    val floating = floatingLabel(label, value.isEmpty())
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.then(floating.room).fieldSemantics(options),
        enabled = options.mode.isEnabled,
        label = floating.label,
        placeholder = options.hint?.let { { Text(it) } },
        leadingIcon = options.leadingIcon?.let { { Icon(it, contentDescription = null) } },
        trailingIcon = options.mode.passwordToggle(masked) { revealed = !revealed },
        supportingText = options.supportingText(),
        isError = options.errorText != null,
        singleLine = options.maxLines == 1,
        maxLines = options.maxLines,
        visualTransformation = if (masked) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = options.keyboardOptions(),
        keyboardActions = KeyboardActions(onAny = { options.onImeAction?.invoke() }),
        shape = RoundedCornerShape(GatunoRadius.md),
        colors = fieldColors(),
    )
}

/**
 * The field for a caller that also owns the selection, such as a code that is selected for retyping.
 * It masks nothing: a mode of a password here only stops the input.
 */
@Composable
fun AppTextField(
    value: TextFieldValue,
    onValueChange: (TextFieldValue) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    options: TextFieldOptions = TextFieldOptions(),
) {
    val floating = floatingLabel(label, value.text.isEmpty())
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.then(floating.room).fieldSemantics(options),
        enabled = options.mode.isEnabled,
        label = floating.label,
        placeholder = options.hint?.let { { Text(it) } },
        leadingIcon = options.leadingIcon?.let { { Icon(it, contentDescription = null) } },
        supportingText = options.supportingText(),
        isError = options.errorText != null,
        singleLine = options.maxLines == 1,
        maxLines = options.maxLines,
        keyboardOptions = options.keyboardOptions(),
        keyboardActions = KeyboardActions(onAny = { options.onImeAction?.invoke() }),
        shape = RoundedCornerShape(GatunoRadius.md),
        colors = fieldColors(),
    )
}

internal fun TextFieldOptions.supportingText(): (@Composable () -> Unit)? =
    when {
        errorText != null -> ({ ErrorText(errorText) })
        helpText != null -> ({ Text(helpText) })
        else -> null
    }

/**
 * The error under the field, in the text colour behind an icon in the error colour (#975). The text is
 * a polite live region, so a screen reader announces it when it appears; the icon repeats what the
 * field already says, so it has no description.
 */
@Composable
private fun ErrorText(text: String) {
    val style = LocalTextStyle.current
    val (size, line) = with(LocalDensity.current) { style.fontSize.toDp() to style.lineHeight.toDp() }
    Row(horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        // Centred on the first line.
        Icon(
            AlertCircleIcon,
            contentDescription = null,
            modifier = Modifier.padding(top = (line - size) / 2).size(size),
            tint = MaterialTheme.colorScheme.error,
        )
        Text(text, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    }
}

/**
 * The colour of the texts of a field with an error, its label among them. The error colour is 4.2:1 on
 * Light, so the border and the icon say that it is an error (#975). `ContrastTest` checks this pair.
 */
internal fun fieldErrorInk(scheme: ColorScheme): Color = scheme.onBackground

internal fun TextFieldOptions.keyboardOptions(): KeyboardOptions =
    KeyboardOptions(
        keyboardType =
            if (mode.isPassword) KeyboardType.Password else keyboardType,
        imeAction = imeAction,
    )

internal fun Modifier.fieldSemantics(options: TextFieldOptions): Modifier =
    semantics {
        options.autofillType?.let { contentType = it }
        options.errorText?.let { error(it) }
    }

@Suppress("NoBooleanParameter") // whether the text is hidden now, which only the field knows
private fun FieldMode.passwordToggle(
    masked: Boolean,
    onToggle: () -> Unit,
): (@Composable () -> Unit)? = if (isPassword) ({ PasswordToggle(masked, onToggle.takeIf { isEnabled }) }) else null

@Composable
private fun PasswordToggle(
    masked: Boolean,
    onToggle: (() -> Unit)?,
) {
    val description = stringResource(if (masked) R.string.common_show_password else R.string.common_hide_password)
    IconButton(onClick = { onToggle?.invoke() }, enabled = onToggle != null) {
        Icon(if (masked) EyeIcon else EyeOffIcon, contentDescription = description)
    }
}

@Composable
internal fun fieldColors(): TextFieldColors {
    val container = MaterialTheme.colorScheme.surfaceContainerHighest.copy(alpha = CONTAINER_ALPHA)
    return OutlinedTextFieldDefaults.colors(
        focusedContainerColor = container,
        unfocusedContainerColor = container,
        disabledContainerColor = container,
        errorContainerColor = container,
        errorLabelColor = fieldErrorInk(MaterialTheme.colorScheme),
        errorSupportingTextColor = fieldErrorInk(MaterialTheme.colorScheme),
    )
}
