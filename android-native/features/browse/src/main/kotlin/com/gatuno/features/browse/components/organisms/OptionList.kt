package com.gatuno.features.browse.components.organisms

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BrowseFilterOption
import com.gatuno.core.ffi.BrowseFilterOptions
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.browse.OptionBlock
import com.gatuno.features.browse.OptionIndex
import com.gatuno.features.browse.R
import com.gatuno.features.browse.TypedText
import com.gatuno.features.browse.components.molecules.BooksNote
import com.gatuno.features.browse.components.molecules.CardRow
import com.gatuno.features.browse.components.molecules.ChipRows
import com.gatuno.features.browse.components.molecules.GroupTitle
import com.gatuno.features.browse.components.molecules.OptionsFailed
import com.gatuno.features.browse.components.molecules.OptionsLoading
import com.gatuno.features.browse.components.molecules.OptionsSearch
import com.gatuno.features.browse.folded
import com.gatuno.features.browse.text

/** The options of a list and what narrows them. */
internal data class OptionSource(
    val options: BrowseFilterOptions,
    val index: OptionIndex,
    val typed: TypedText,
    val groups: FilterGroups,
)

/** A group whose options come from the server: thousands of them are blocks of the lazy list. */
internal class OptionList(
    val key: String,
    val title: Int,
    val hint: Int,
) {
    fun rows(
        source: OptionSource,
        logics: List<CardRow>,
        chip: @Composable (BrowseFilterOption) -> Unit,
    ): List<CardRow> {
        val name = CardRow("$key title") { GroupTitle(title) }
        val rest =
            when (source.options) {
                BrowseFilterOptions.Loading -> listOf(CardRow("$key loading") { OptionsLoading() })
                is BrowseFilterOptions.Failed -> listOf(CardRow("$key failed") { Failure(source) })
                is BrowseFilterOptions.Ready ->
                    listOf(
                        CardRow(
                            "$key search",
                        ) { OptionsSearch(hint, source.typed, source.groups.searchOf("$key search")) },
                    ) +
                        chips(source, chip) +
                        logics
            }
        return listOf(name) + rest
    }

    private fun chips(
        source: OptionSource,
        chip: @Composable (BrowseFilterOption) -> Unit,
    ): List<CardRow> {
        val blocks = source.index.blocks(source.typed.value.text)
        if (blocks.isEmpty()) return listOf(CardRow("$key none") { NoOptions() })
        return blocks.mapIndexed { index, block ->
            CardRow(
                "$key $index",
                gap =
                    if (index ==
                        blocks.lastIndex
                    ) {
                        GatunoSpacing.sm
                    } else {
                        0.dp
                    },
            ) { Block(block, chip) }
        }
    }
}

@Composable
private fun Block(
    block: OptionBlock,
    chip: @Composable (BrowseFilterOption) -> Unit,
) {
    ChipRows { block.options.forEach { chip(it) } }
}

@Composable
private fun NoOptions() = BooksNote(stringResource(R.string.browse_books_filter_no_options))

/** Offline there is nothing to retry: the core asks again when the server is back. */
@Composable
private fun Failure(source: OptionSource) {
    if (isNotSaved(source.options)) {
        BooksNote(stringResource(R.string.browse_books_filter_offline_not_saved))
    } else {
        OptionsFailed(source.groups::retryOptions)
    }
}

/** The options the app knows itself, narrowed by [typed]. */
@Composable
internal fun <T> FixedOptions(
    options: () -> List<T>,
    name: (T) -> Int,
    typed: TypedText,
    chip: @Composable (T, String) -> Unit,
) {
    val asked = folded(typed.value.text.trim())
    val found = options().map { it to stringResource(name(it)) }.filter { asked in folded(it.second) }
    if (found.isEmpty()) NoOptions() else ChipRows { found.forEach { (option, text) -> chip(option, text) } }
}
