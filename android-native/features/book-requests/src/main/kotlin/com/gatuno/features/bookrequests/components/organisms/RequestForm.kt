package com.gatuno.features.bookrequests.components.organisms

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.TextFieldBuffer
import androidx.compose.foundation.text.input.delete
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookRequestField
import com.gatuno.core.ffi.BookRequestFormStage
import com.gatuno.core.ffi.BookRequestFormState
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.atoms.FieldMode
import com.gatuno.designsystem.components.atoms.TextFieldOptions
import com.gatuno.designsystem.components.molecules.FormMessage
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.window.currentWindowClass
import com.gatuno.features.bookrequests.FieldInput
import com.gatuno.features.bookrequests.FormActions
import com.gatuno.features.bookrequests.R
import com.gatuno.features.bookrequests.RequestInputs
import com.gatuno.features.bookrequests.components.molecules.RequestField
import com.gatuno.features.bookrequests.errorRes
import com.gatuno.features.bookrequests.kind
import com.gatuno.features.bookrequests.noteRes
import com.gatuno.features.bookrequests.takesInput

/** The widest the fields get. */
private val FieldMaxWidth = 480.dp

/** How many lines a long address or reason shows before it scrolls in its field. */
private const val LONG_TEXT_LINES = 8

/** Why the last submit failed, over the fields and the button (`REQ-C6`, `REQ-C8`). */
@Composable
internal fun RequestForm(
    state: BookRequestFormState,
    inputs: RequestInputs,
    actions: FormActions,
    modifier: Modifier = Modifier,
) {
    val scroll = rememberScrollState()
    val error = state.error
    // The button that was tapped can be far below the message.
    LaunchedEffect(error) { if (error != null) scroll.animateScrollTo(0) }
    val edge = currentWindowClass().edge
    Column(modifier.fillMaxSize().verticalScroll(scroll), horizontalAlignment = Alignment.CenterHorizontally) {
        Column(
            modifier = Modifier.widthIn(max = FieldMaxWidth + edge * 2).fillMaxWidth().padding(edge),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        ) {
            if (error != null) FormMessage(stringResource(error.noteRes()), kind = error.kind)
            BookRequestField.entries.forEach { FormField(it, state, inputs[it], actions) }
            AppButton(
                label = ButtonLabel(stringResource(R.string.book_requests_form_submit)),
                onClick = actions.submit,
                modifier = Modifier.fillMaxWidth(),
                state = state.stage.button,
            )
        }
    }
}

private val BookRequestFormStage.button: ButtonState
    get() =
        when (this) {
            BookRequestFormStage.NOT_READY -> ButtonState.Disabled
            BookRequestFormStage.READY -> ButtonState.Enabled
            BookRequestFormStage.SUBMITTING, BookRequestFormStage.SENT -> ButtonState.Loading
        }

@Composable
private fun FormField(
    field: BookRequestField,
    state: BookRequestFormState,
    input: FieldInput,
    actions: FormActions,
) {
    val focus = LocalFocusManager.current
    val last = field == BookRequestField.REASON
    val options =
        TextFieldOptions(
            hint = stringResource(field.hintRes),
            errorText = state.errorRes(field, input)?.let { stringResource(it) },
            keyboardType = if (field == BookRequestField.URL) KeyboardType.Uri else KeyboardType.Text,
            // The reason can have several lines, so its key breaks the line.
            imeAction = if (last) ImeAction.Default else ImeAction.Next,
            onImeAction = { focus.moveFocus(FocusDirection.Down) },
            mode = if (state.takesInput) FieldMode.Enabled else FieldMode.Disabled,
            maxLines = if (field == BookRequestField.TITLE) 1 else LONG_TEXT_LINES,
        )
    RequestField(input, stringResource(field.labelRes), options, typed = {
        field.keep(this)
        input.typed()
        actions.type(field, asCharSequence().toString())
    })
}

/** An address is drawn over several lines but is one: a break that was pasted or typed is no part of it. */
private fun BookRequestField.keep(text: TextFieldBuffer) {
    if (this != BookRequestField.URL) return
    for (at in text.length - 1 downTo 0) {
        if (text.charAt(at) == '\n' || text.charAt(at) == '\r') text.delete(at, at + 1)
    }
}

private val BookRequestField.labelRes: Int
    @StringRes get() =
        when (this) {
            BookRequestField.TITLE -> R.string.book_requests_form_title
            BookRequestField.URL -> R.string.book_requests_form_url
            BookRequestField.REASON -> R.string.book_requests_form_reason
        }

private val BookRequestField.hintRes: Int
    @StringRes get() =
        when (this) {
            BookRequestField.TITLE -> R.string.book_requests_form_title_hint
            BookRequestField.URL -> R.string.book_requests_form_url_hint
            BookRequestField.REASON -> R.string.book_requests_form_reason_hint
        }
