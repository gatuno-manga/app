package com.gatuno.features.bookrequests.components.molecules

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import com.gatuno.designsystem.components.atoms.AppTextField
import com.gatuno.designsystem.components.atoms.TextFieldOptions
import com.gatuno.features.bookrequests.FieldInput

/**
 * A field of the form with its label (`REQ-A1`) and, under it, what is wrong with it. The example of
 * [options] shows while it is empty. [typed] sees what the user types.
 */
@Composable
internal fun RequestField(
    input: FieldInput,
    label: String,
    options: TextFieldOptions,
    typed: InputTransformation,
    modifier: Modifier = Modifier,
) {
    AppTextField(
        state = input.state,
        label = label,
        modifier = modifier.fillMaxWidth().onFocusChanged(input::focus),
        options = options,
        inputTransformation = typed,
    )
}
