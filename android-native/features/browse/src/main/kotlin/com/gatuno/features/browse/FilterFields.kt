package com.gatuno.features.browse

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.input.TextFieldValue
import com.gatuno.core.ffi.BrowseFilterOption
import com.gatuno.core.ffi.BrowseFilterOptions
import java.text.Normalizer
import java.util.Locale

/** The most digits of a year: the core takes 1 to 9999, and what is past it would be no year. */
private const val YEAR_DIGITS = 4

/**
 * What the filter sheet holds besides the draft of the core: the year as it is typed, what narrows
 * each list of options and where the sheet is scrolled to. It lives as long as the draft, over both
 * forms of the sheet, so it is in the ViewModel and is not saved: process death ends the draft, and
 * a text that came back alone would show a filter that is not there.
 */
@Stable
internal class FilterFields(
    year: UInt?,
) {
    val year = TypedText(year?.toString().orEmpty())
    val types = TypedText()
    val sensitive = TypedText()
    val tags = TypedText()
    val authors = TypedText()
    val scroll = LazyListState()
}

/** The text of one field. */
@Stable
internal class TypedText(
    first: String = "",
) {
    var value by mutableStateOf(TextFieldValue(first))
}

/** What of [typed] is a year: up to four digits, with no zero before them. */
internal fun yearText(typed: TextFieldValue): TextFieldValue {
    val digits =
        typed.text
            .filter { it in '0'..'9' }
            .trimStart('0')
            .take(YEAR_DIGITS)
    // The same text keeps the selection and what the keyboard is composing.
    return if (digits == typed.text) typed else typed.copy(text = digits)
}

/**
 * The options of a list, with their names ready to be matched once per list and not per letter.
 * Thousands of names take a while, so a long list is made off the main thread.
 */
internal class OptionIndex(
    options: BrowseFilterOptions,
    first: Set<String>,
) {
    private val entries: List<Entry> =
        (options as? BrowseFilterOptions.Ready)
            ?.options
            .orEmpty()
            // The ones chosen when the sheet opened come first, so a long list does not hide them.
            .sortedBy { it.labelId !in first }
            .map { Entry(it, folded(it.name)) }

    private var asked: String? = null
    private var answered: List<OptionBlock> = emptyList()

    /**
     * The options whose name has [text], in blocks a lazy list draws one by one. The last answer is
     * kept, so a letter typed in another field or a tap on a chip does not go over the list again.
     */
    fun blocks(text: String): List<OptionBlock> {
        val narrowed = folded(text.trim())
        if (narrowed != asked) {
            answered = matching(narrowed)
            asked = narrowed
        }
        return answered
    }

    private fun matching(asked: String): List<OptionBlock> {
        val found = if (asked.isEmpty()) entries else entries.filter { asked in it.folded }
        return found.chunked(BLOCK) { block -> OptionBlock(block.map(Entry::option)) }
    }

    private class Entry(
        val option: BrowseFilterOption,
        val folded: String,
    )

    private companion object {
        const val BLOCK = 48
    }
}

/** A few options that are drawn together. */
internal data class OptionBlock(
    val options: List<BrowseFilterOption>,
)

private val Marks = Regex("\\p{Mn}+")

/** [text] with no accents and in lower case, so "acao" finds "Ação". */
internal fun folded(text: String): String =
    Normalizer.normalize(text, Normalizer.Form.NFD).replace(Marks, "").lowercase(Locale.ROOT)
