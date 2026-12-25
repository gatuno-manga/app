package com.gatuno.features.browse.components.organisms

import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import com.gatuno.core.ffi.BrowseBookType
import com.gatuno.core.ffi.BrowseFilterEdit
import com.gatuno.core.ffi.BrowseFilterSheet
import com.gatuno.core.ffi.BrowsePick
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.browse.BooksCommand
import com.gatuno.features.browse.FilterFields
import com.gatuno.features.browse.OptionIndex
import com.gatuno.features.browse.R
import com.gatuno.features.browse.components.atoms.OptionChip
import com.gatuno.features.browse.components.molecules.CardRow
import com.gatuno.features.browse.components.molecules.GroupTitle
import com.gatuno.features.browse.components.molecules.LogicSelect
import com.gatuno.features.browse.components.molecules.LogicTexts
import com.gatuno.features.browse.components.molecules.OptionsSearch
import com.gatuno.features.browse.components.molecules.YearFilter
import com.gatuno.features.browse.components.molecules.filterCard
import com.gatuno.features.browse.text

private val IncludedLogic =
    LogicTexts(
        R.string.browse_books_included_logic,
        R.string.browse_books_included_any,
        R.string.browse_books_included_all,
    )
private val ExcludedLogic =
    LogicTexts(
        R.string.browse_books_excluded_logic,
        R.string.browse_books_excluded_any,
        R.string.browse_books_excluded_all,
    )
private val AuthorLogic =
    LogicTexts(R.string.browse_books_author_logic, R.string.browse_books_author_any, R.string.browse_books_author_all)

/** Where the edits go, and what happens when the search field of the row of a key takes the focus. */
internal class FilterEvents(
    val send: (BooksCommand) -> Unit,
    val onSearch: (String) -> Unit,
)

/** The draft, the texts of its fields and where its edits go, for the groups of the filter sheet. */
internal class FilterGroups(
    val sheet: BrowseFilterSheet,
    val fields: FilterFields,
    private val events: FilterEvents,
) {
    val draft = sheet.draft
    val included = draft.includedTags.toSet()
    val excluded = draft.excludedTags.toSet()
    val authors = draft.authors.toSet()

    fun edit(edit: BrowseFilterEdit) = events.send(BooksCommand.EditFilter(edit))

    fun retryOptions() = events.send(BooksCommand.RetryOptions)

    /** Goes on the search field of the row [key], whose options are under it. */
    fun searchOf(key: String): Modifier = Modifier.onFocusChanged { if (it.isFocused) events.onSearch(key) }
}

/** The cards of the filter sheet: year, types and sensitive content, then the tags and the authors. */
internal fun LazyListScope.filterCards(
    groups: FilterGroups,
    tags: OptionIndex?,
    authors: OptionIndex?,
) {
    filterCard(yearRows(groups) + typeRows(groups) + sensitiveRows(groups))
    filterCard(tagRows(groups, tags))
    filterCard(authorRows(groups, authors))
}

private val picked = { chosen: Boolean -> if (chosen) BrowsePick.CHOSEN else BrowsePick.OFF }

private fun yearRows(groups: FilterGroups): List<CardRow> =
    listOf(
        CardRow("year title") { GroupTitle(R.string.browse_books_publication_year) },
        CardRow("year") { YearFilter(groups.draft, groups.fields.year, groups::edit) },
    )

private fun typeRows(groups: FilterGroups): List<CardRow> =
    listOf(
        CardRow("types title") { GroupTitle(R.string.browse_books_types, Modifier.padding(top = GatunoSpacing.sm)) },
        CardRow("types search") {
            OptionsSearch(R.string.browse_books_filter_types_hint, groups.fields.types, groups.searchOf("types search"))
        },
        CardRow("types") {
            FixedOptions({ BrowseBookType.entries }, { it.text }, groups.fields.types) { type, text ->
                OptionChip(text, chosen = type in groups.draft.bookTypes, onChange = {
                    groups.edit(BrowseFilterEdit.Type(type, picked(it)))
                })
            }
        },
    )

/** None while the setting hides sensitive content: the core then offers no class. */
private fun sensitiveRows(groups: FilterGroups): List<CardRow> {
    if (groups.sheet.sensitive.isEmpty()) return emptyList()
    val typed = groups.fields.sensitive
    return listOf(
        CardRow("sensitive title") {
            GroupTitle(R.string.browse_books_sensitive_content, Modifier.padding(top = GatunoSpacing.sm))
        },
        CardRow("sensitive search") {
            OptionsSearch(R.string.browse_books_filter_sensitive_hint, typed, groups.searchOf("sensitive search"))
        },
        CardRow("sensitive") {
            FixedOptions({ groups.sheet.sensitive }, { it.text }, typed) { sensitive, text ->
                OptionChip(text, chosen = sensitive in groups.draft.sensitive, onChange = {
                    groups.edit(BrowseFilterEdit.Sensitive(sensitive, picked(it)))
                })
            }
        },
    )
}

private fun tagRows(
    groups: FilterGroups,
    index: OptionIndex?,
): List<CardRow> {
    val list = OptionList("tags", R.string.browse_books_tags, R.string.browse_books_filter_tags_hint)
    val logics =
        listOf(
            CardRow("tags included") {
                LogicSelect(groups.draft.includedTagLogic, IncludedLogic, {
                    groups.edit(BrowseFilterEdit.IncludedTagLogic(it))
                })
            },
            CardRow("tags excluded") {
                LogicSelect(groups.draft.excludedTagLogic, ExcludedLogic, {
                    groups.edit(BrowseFilterEdit.ExcludedTagLogic(it))
                })
            },
        )
    val source = OptionSource(groups.sheet.tags, index, groups.fields.tags, groups)
    return list.rows(source, logics) { TagOption(it, groups) }
}

private fun authorRows(
    groups: FilterGroups,
    index: OptionIndex?,
): List<CardRow> {
    val list = OptionList("authors", R.string.browse_books_authors, R.string.browse_books_filter_authors_hint)
    val logic =
        CardRow("authors logic") {
            LogicSelect(groups.draft.authorLogic, AuthorLogic, { groups.edit(BrowseFilterEdit.AuthorLogic(it)) })
        }
    val typed = groups.fields.authors
    val source = OptionSource(groups.sheet.authors, index, typed, groups)
    return list.rows(source, listOf(logic)) { author ->
        OptionChip(author.name, chosen = author.labelId in groups.authors, onChange = {
            groups.edit(BrowseFilterEdit.Author(author.labelId, picked(it)))
        })
    }
}
