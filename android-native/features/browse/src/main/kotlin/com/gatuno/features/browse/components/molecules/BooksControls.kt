package com.gatuno.features.browse.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BrowseState
import com.gatuno.designsystem.components.autoSizeDownToUnscaled
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.browse.BooksCommand
import com.gatuno.features.browse.BooksSheet
import com.gatuno.features.browse.R
import com.gatuno.features.browse.SheetOpeners
import com.gatuno.features.browse.components.BrowseIcons
import com.gatuno.features.browse.components.atoms.ActiveFilterChip
import com.gatuno.features.browse.components.atoms.ControlButton
import com.gatuno.features.browse.id
import com.gatuno.features.browse.text
import com.gatuno.features.browse.textOf
import com.gatuno.features.browse.tone

/** What the 48 dp target of the last button adds past the 44 dp tile, so the tile ends at the edge. */
private val TargetOverhang = 2.dp

/** The current sort and the three buttons that open the sheets, the last with the filter count. */
@Composable
internal fun BooksControls(
    state: BrowseState,
    openers: SheetOpeners,
    onOpen: (BooksSheet) -> Unit,
    modifier: Modifier = Modifier,
) {
    val sort = stringResource(state.query.sort.text)
    val count = state.activeFilterCount.toInt()
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        SortLabel(sort, found = if (state.books.isEmpty()) null else state.total.toInt(), Modifier.weight(1f))
        Row(Modifier.offset(x = TargetOverhang), horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
            BooksSheet.entries.forEach { sheet ->
                ControlButton(
                    icon = sheet.icon,
                    label = labelOf(sheet, sort, count),
                    onClick = { onOpen(sheet) },
                    modifier = openers.control(sheet),
                    count = if (sheet == BooksSheet.Filters) count else 0,
                )
            }
        }
    }
}

private val BooksSheet.icon: ImageVector
    get() =
        when (this) {
            BooksSheet.Sort -> BrowseIcons.Sort
            BooksSheet.View -> BrowseIcons.ViewOptions
            BooksSheet.Filters -> BrowseIcons.Filter
        }

/** The name of the button of a [sheet]: with the current [sort], and with the [count] of the filters. */
@Composable
private fun labelOf(
    sheet: BooksSheet,
    sort: String,
    count: Int,
): String =
    when {
        sheet == BooksSheet.Sort -> stringResource(R.string.browse_books_sort_action, sort)
        sheet == BooksSheet.View -> stringResource(R.string.browse_books_view_options)
        count > 0 -> stringResource(R.string.browse_books_filter_action, count)
        else -> stringResource(R.string.browse_books_filter_title)
    }

/**
 * The sort as text. The sort button says it to a screen reader, so there this node says how many
 * books were [found] instead: it is empty while a new search loads, so each settled search is
 * announced once, and a next page, which changes no count, is not.
 *
 * It wraps to a second line, which the row has room for at font scale 1.0 and grows for at a larger
 * one. A sort that does not fit even so (a long word in a narrow window) is drawn smaller.
 */
@Composable
private fun SortLabel(
    sort: String,
    found: Int?,
    modifier: Modifier = Modifier,
) {
    val count = found?.let { pluralStringResource(R.plurals.browse_books_found, it, it) }
    val style = MaterialTheme.typography.labelMedium
    Box(
        modifier.clearAndSetSemantics {
            liveRegion = LiveRegionMode.Polite
            if (count != null) contentDescription = count
        },
    ) {
        Text(
            text = sort,
            style = style,
            color = LocalGatunoColors.current.textSecondary,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            autoSize = autoSizeDownToUnscaled(style),
        )
    }
}

/** The applied values as chips; a tap on one takes it out (`BOOK-C6`). */
@Composable
internal fun ActiveFilters(
    state: BrowseState,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    FlowRow(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        state.activeFilters.forEach { active ->
            key(active.id) {
                val text = textOf(active)
                ActiveFilterChip(
                    text = text,
                    tone = active.tone,
                    removeLabel = stringResource(R.string.browse_books_filter_remove, text),
                    onRemove = { onCommand(BooksCommand.RemoveFilter(active)) },
                )
            }
        }
    }
}
