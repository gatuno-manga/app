package com.gatuno.features.browse.components.organisms

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BrowseFailure
import com.gatuno.core.ffi.BrowseFilterOptions
import com.gatuno.core.ffi.BrowseFilterSheet
import com.gatuno.core.ffi.BrowseSource
import com.gatuno.core.ffi.BrowseState
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.browse.BooksCommand
import com.gatuno.features.browse.FilterFields
import com.gatuno.features.browse.OptionIndex
import com.gatuno.features.browse.R
import com.gatuno.features.browse.WindowClass
import com.gatuno.features.browse.components.BrowseIcons
import com.gatuno.features.browse.components.molecules.BooksNote
import com.gatuno.features.browse.currentWindowClass
import com.gatuno.features.browse.rememberFilterFields
import kotlinx.coroutines.launch

/** Under this height, as with the keyboard over a phone on its side, Apply scrolls with the filters. */
private val PinnedFrom = 240.dp

/** What the filter sheet draws: the core's [sheet], the texts of its fields and where it is scrolled to. */
@Immutable
internal data class FilterContent(
    val sheet: BrowseFilterSheet,
    val fields: FilterFields,
    val scroll: LazyListState,
    /** Whether the options and the books are what this device has saved (`BOOK-O6`). */
    val saved: Boolean,
)

/** What the filter sheet does; [onClose] is null where the sheet itself has a way to close it. */
@Immutable
internal class FilterActions(
    val onCommand: (BooksCommand) -> Unit,
    val onApply: () -> Unit,
    val onClose: (() -> Unit)? = null,
)

/**
 * The filters over the draft of the core (`BOOK-C5`): a bottom sheet, and a side sheet on an expanded
 * window (`BOOK-C7`). The draft is in the core and the fields are here, over both forms, so a
 * rotation that swaps one for the other loses neither.
 */
@Composable
internal fun FilterSheet(
    sheet: BrowseFilterSheet,
    state: BrowseState,
    onCommand: (BooksCommand) -> Unit,
) {
    val fields = rememberFilterFields(sheet.draft.year)
    val content = FilterContent(sheet, fields, rememberLazyListState(), answersFromDevice(state, sheet))
    val name = stringResource(R.string.browse_books_filter_title)
    val cancel = { onCommand(BooksCommand.CancelFilters) }
    val apply = { onCommand(BooksCommand.ApplyFilters) }
    if (currentWindowClass() == WindowClass.Expanded) {
        SideSheet(name, cancel) { FilterPanel(content, FilterActions(onCommand, apply, cancel)) }
    } else {
        // Apply and Cancel both end the sheet; the one that was asked for is sent once it slid away.
        val applying = remember { booleanArrayOf(false) }
        BottomSheet(name, onClose = { if (applying[0]) apply() else cancel() }) { close ->
            val slideAndApply = {
                applying[0] = true
                close()
            }
            FilterPanel(content, FilterActions(onCommand, slideAndApply))
        }
    }
}

private fun answersFromDevice(
    state: BrowseState,
    sheet: BrowseFilterSheet,
): Boolean =
    state.source == BrowseSource.DEVICE ||
        state.offlineNotice != null ||
        isNotSaved(sheet.tags) ||
        isNotSaved(sheet.authors)

/** Offline, and the list of options was never saved. */
internal fun isNotSaved(options: BrowseFilterOptions): Boolean =
    options is BrowseFilterOptions.Failed && options.failure is BrowseFailure.Offline

@Composable
private fun FilterPanel(
    content: FilterContent,
    actions: FilterActions,
    modifier: Modifier = Modifier,
) {
    BoxWithConstraints(modifier.fillMaxSize()) {
        val pinned = maxHeight >= PinnedFrom
        Column {
            FilterHeader(content, actions)
            FilterList(content, actions, Modifier.weight(1f)) { if (!pinned) ApplyButton(actions.onApply) }
            if (pinned) ApplyButton(actions.onApply, Modifier.padding(horizontal = GatunoSpacing.lg))
        }
    }
}

@Composable
private fun ApplyButton(
    onApply: () -> Unit,
    modifier: Modifier = Modifier,
) {
    AppButton(
        label = ButtonLabel(stringResource(R.string.browse_books_apply_filters)),
        onClick = onApply,
        modifier = modifier.fillMaxWidth().padding(vertical = GatunoSpacing.md),
    )
}

@Composable
private fun FilterHeader(
    content: FilterContent,
    actions: FilterActions,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(start = GatunoSpacing.lg, end = GatunoSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SheetTitle(
            stringResource(R.string.browse_books_filter_title),
            Modifier.weight(1f).padding(vertical = GatunoSpacing.sm),
        )
        AppTextButton(
            label = ButtonLabel(stringResource(R.string.browse_books_clear_filters)),
            onClick = {
                content.fields.year.value = TextFieldValue()
                actions.onCommand(BooksCommand.ClearFilters)
            },
            state = if (content.sheet.chosen.isEmpty()) ButtonState.Disabled else ButtonState.Enabled,
        )
        actions.onClose?.let {
            AppIconButton(BrowseIcons.Close, stringResource(R.string.browse_books_filter_close), it)
        }
    }
}

@Composable
private fun FilterList(
    content: FilterContent,
    actions: FilterActions,
    modifier: Modifier = Modifier,
    after: @Composable () -> Unit,
) {
    val sheet = content.sheet
    val tags = rememberOptions(sheet.tags) { sheet.draft.includedTags + sheet.draft.excludedTags }
    val authors = rememberOptions(sheet.authors) { sheet.draft.authors }
    val groups = rememberGroups(content, actions.onCommand)
    LazyColumn(
        modifier = modifier.fillMaxWidth(),
        state = content.scroll,
        contentPadding = PaddingValues(horizontal = GatunoSpacing.lg, vertical = GatunoSpacing.sm),
    ) {
        if (content.saved) {
            item(key = "limits") {
                val limits = stringResource(R.string.browse_books_offline_filters_notice)
                BooksNote(limits, Modifier.padding(bottom = GatunoSpacing.md))
            }
        }
        filterCards(groups, tags, authors)
        item(key = "after") { after() }
    }
}

@Composable
private fun rememberGroups(
    content: FilterContent,
    onCommand: (BooksCommand) -> Unit,
): FilterGroups {
    val command by rememberUpdatedState(onCommand)
    val scope = rememberCoroutineScope()
    return remember(content) {
        val events = FilterEvents({ command(it) }, { scope.launch { content.scroll.showAtTheTop(it) } })
        FilterGroups(content.sheet, content.fields, events)
    }
}

/** Scrolls to the visible item of [key], so that what is under it shows over the keyboard. */
private suspend fun LazyListState.showAtTheTop(key: String) {
    val item = layoutInfo.visibleItemsInfo.firstOrNull { it.key == key }
    if (item != null) animateScrollToItem(item.index)
}

/** The options of a list, in the order they had when the sheet opened. */
@Composable
private fun rememberOptions(
    options: BrowseFilterOptions,
    chosen: () -> List<String>,
): OptionIndex {
    val first = remember { chosen().toSet() }
    return remember(options) { OptionIndex(options, first) }
}
