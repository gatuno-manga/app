package com.gatuno.features.bookrequests

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.focus.FocusState
import com.gatuno.core.ffi.BookRequestField

/**
 * What is typed in a field of the form, and whether the user was in it ([touched]), which is when its
 * error may show. The field owns its text and the core follows it: a text that came back from the core
 * a moment later would move the cursor. It is saved, so the form is as it was after process death.
 */
@Stable
internal class FieldInput(
    text: String = "",
    touched: Boolean = false,
) {
    val state = TextFieldState(text)
    val text: String get() = state.text.toString()
    var touched: Boolean by mutableStateOf(touched)
        private set
    private var focused = false

    /** The user changed the text of [state]. */
    fun typed() {
        touched = true
    }

    /** Leaving the field counts, arriving does not. */
    fun focus(state: FocusState) {
        if (focused && !state.isFocused) touched = true
        focused = state.isFocused
    }

    companion object {
        val Saver: Saver<FieldInput, Any> =
            listSaver(
                save = { listOf(it.text, it.touched) },
                restore = { (text, touched) -> FieldInput(text as String, touched as Boolean) },
            )
    }
}

/** The three fields of the form. */
@Immutable
internal class RequestInputs(
    private val inputs: Map<BookRequestField, FieldInput>,
) {
    operator fun get(field: BookRequestField): FieldInput = inputs.getValue(field)
}

@Composable
internal fun rememberRequestInputs(): RequestInputs {
    val inputs =
        BookRequestField.entries.associateWith { field ->
            rememberSaveable(field, saver = FieldInput.Saver) { FieldInput() }
        }
    return remember { RequestInputs(inputs) }
}
