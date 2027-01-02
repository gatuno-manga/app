package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextFieldColors
import androidx.compose.material3.TextFieldLabelPosition
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.LocalGatunoColors

/**
 * The field for a caller that holds a [TextFieldState]. The hint of [options] shows whenever the field
 * is empty, also before it has the focus, so the label stays over the border. [inputTransformation]
 * sees what the user types. It takes no password mode.
 */
@Composable
fun AppTextField(
    state: TextFieldState,
    label: String,
    modifier: Modifier = Modifier,
    options: TextFieldOptions = TextFieldOptions(),
    inputTransformation: InputTransformation? = null,
) {
    require(!options.mode.isPassword) { "a password is a field of a String" }
    val raised = options.hint != null
    val floating = floatingLabel(label, state.text.isEmpty() && !raised)
    OutlinedTextField(
        state = state,
        modifier = modifier.then(floating.room).fieldSemantics(options),
        enabled = options.mode.isEnabled,
        labelPosition = TextFieldLabelPosition.Attached(alwaysMinimize = raised),
        label = { floating.label() },
        placeholder = options.hint?.let { { Text(it) } },
        leadingIcon = options.leadingIcon?.let { { Icon(it, contentDescription = null) } },
        supportingText = options.supportingText(),
        isError = options.errorText != null,
        inputTransformation = inputTransformation,
        lineLimits = options.lineLimits(),
        keyboardOptions = options.keyboardOptions(),
        onKeyboardAction = options.onImeAction?.let { action -> KeyboardActionHandler { action() } },
        shape = RoundedCornerShape(GatunoRadius.md),
        colors = exampleColors(),
    )
}

/** The colours of a field whose example is muted, so that it is not read as something typed. */
@Composable
private fun exampleColors(): TextFieldColors {
    val muted = LocalGatunoColors.current.textMuted
    return fieldColors().copy(focusedPlaceholderColor = muted, unfocusedPlaceholderColor = muted)
}

private fun TextFieldOptions.lineLimits(): TextFieldLineLimits =
    if (maxLines == 1) TextFieldLineLimits.SingleLine else TextFieldLineLimits.MultiLine(maxHeightInLines = maxLines)
