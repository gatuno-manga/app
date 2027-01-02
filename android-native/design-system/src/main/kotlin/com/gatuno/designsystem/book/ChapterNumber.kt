package com.gatuno.designsystem.book

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.R

/**
 * The number of a chapter as the app writes it: a whole number without decimals, and any other with the
 * decimal separator of the language of the app, so chapter 10.5 is between 10 and 11.
 */
@Composable
fun chapterNumberText(number: Double): String {
    val whole = number.toLong()
    if (number == whole.toDouble()) return whole.toString()
    // A string of the app and not the locale of the phone: it follows the language the texts are in.
    return number.toString().replace(".", stringResource(R.string.book_chapter_decimal_separator))
}

/** [chapterNumberText] for a number that arrives as text; a text that is not a number stays as it is. */
@Composable
fun chapterNumberText(number: String): String = number.toDoubleOrNull()?.let { chapterNumberText(it) } ?: number
