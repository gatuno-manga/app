package com.gatuno.features.bookrequests

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.BookRequestField

/** What the form does with what is typed and with a tap on its button. */
@Immutable
internal class FormActions(
    val type: (BookRequestField, String) -> Unit,
    val submit: () -> Unit,
)
