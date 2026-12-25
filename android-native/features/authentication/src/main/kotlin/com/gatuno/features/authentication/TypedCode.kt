package com.gatuno.features.authentication

import androidx.compose.runtime.Immutable
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue

/**
 * An authentication code as typed, with its selection. A backup code works until it is used, so it
 * is kept as a [Password] is: in the memory of the ViewModel only, and it does not print itself.
 */
@Immutable
class TypedCode(
    internal val value: TextFieldValue = TextFieldValue(),
) {
    val text: String get() = value.text

    /** The code selected as a whole, so typing replaces it (`AUTH-C10`). */
    internal fun selected() = TypedCode(value.copy(selection = TextRange(0, value.text.length)))

    /** The digits of the code: what a set-up takes, also of a pasted `123 456`. */
    internal fun digits(): TypedCode {
        val digits = value.text.filter { it in '0'..'9' }
        return if (digits == value.text) this else TypedCode(TextFieldValue(digits, TextRange(digits.length)))
    }

    override fun toString(): String = "TypedCode"
}
