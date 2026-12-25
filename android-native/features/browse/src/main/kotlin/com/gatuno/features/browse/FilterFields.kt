package com.gatuno.features.browse

import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.input.TextFieldValue
import com.gatuno.core.ffi.BrowseFilterOption
import com.gatuno.core.ffi.BrowseFilterOptions
import java.text.Normalizer
import java.util.Locale

/** The most digits of a year: the core takes 1 to 9999, and what is past it would be no year. */
private const val YEAR_DIGITS = 4

/**
 * The texts of the filter sheet: the year as it is typed and what narrows each list of options. The
 * draft itself is state of the books list object. It lives as long as the sheet, in either form.
 */
@Stable
internal data class FilterFields(
    val year: TypedText,
    val types: TypedText,
    val sensitive: TypedText,
    val tags: TypedText,
    val authors: TypedText,
)

/** The text of one field. */
@Stable
internal class TypedText(
    state: MutableState<TextFieldValue>,
) {
    var value: TextFieldValue by state
}

@Composable
internal fun rememberFilterFields(year: UInt?): FilterFields {
    val typed = rememberText(year?.toString().orEmpty())
    val types = rememberText()
    val sensitive = rememberText()
    val tags = rememberText()
    val authors = rememberText()
    return remember { FilterFields(typed, types, sensitive, tags, authors) }
}

@Composable
private fun rememberText(first: String = ""): TypedText {
    val state = rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(TextFieldValue(first)) }
    return remember(state) { TypedText(state) }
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

/** The options of a list, with their names ready to be matched once per list and not per letter. */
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
        const val BLOCK = 24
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
