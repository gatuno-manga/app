package com.gatuno.features.browse.components.organisms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BrowseLayout
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.designsystem.components.atoms.TextSegment
import com.gatuno.designsystem.components.organisms.AppBottomSheet
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.designsystem.window.WindowClass
import com.gatuno.designsystem.window.currentWindowClass
import com.gatuno.features.browse.BooksCommand
import com.gatuno.features.browse.BooksContent
import com.gatuno.features.browse.BooksSheet
import com.gatuno.features.browse.R
import com.gatuno.features.browse.components.BrowseIcons
import com.gatuno.features.browse.components.atoms.IconSegment
import com.gatuno.features.browse.components.atoms.RadioRow
import com.gatuno.features.browse.text

private const val MOST_COLUMNS = 4

/** The sheet that is open, if any. The filter sheet closes through the core, the others with [onClose]. */
@Composable
internal fun BooksSheets(
    content: BooksContent,
    shown: BooksSheet?,
    onCommand: (BooksCommand) -> Unit,
    onClose: () -> Unit,
) {
    val state = content.state
    when (shown) {
        BooksSheet.Sort -> SortSheet(state.query.sort, onCommand, onClose)
        BooksSheet.View -> state.layout?.let { ViewSheet(it, onCommand, onClose) }
        BooksSheet.Filters -> state.filterSheet?.let { FilterSheet(it, content, onCommand) }
        null -> Unit
    }
}

/** The title of a sheet, a heading. */
@Composable
internal fun SheetTitle(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        modifier = modifier.semantics { heading() },
        style = MaterialTheme.typography.titleLarge,
        color = MaterialTheme.colorScheme.onSurface,
    )
}

/** The eight sorts as radio rows; a tap applies one and closes the sheet (`BOOK-C4`). */
@Composable
private fun SortSheet(
    current: BrowseListSort,
    onCommand: (BooksCommand) -> Unit,
    onClose: () -> Unit,
) {
    val title = stringResource(R.string.browse_books_sort_title)
    AppBottomSheet(title, onClose) { close ->
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = GatunoSpacing.lg)) {
            SheetTitle(title, Modifier.padding(horizontal = GatunoSpacing.lg, vertical = GatunoSpacing.sm))
            Column(Modifier.selectableGroup()) {
                BrowseListSort.entries.forEach { sort ->
                    val choose = {
                        onCommand(BooksCommand.SortBy(sort))
                        close(onClose)
                    }
                    RadioRow(stringResource(sort.text), chosen = sort == current, onChoose = choose)
                }
            }
        }
    }
}

/** The layout and, below medium width, the columns (`BOOK-C8`). A choice shows at once behind the sheet. */
@Composable
private fun ViewSheet(
    layout: BrowseLayout,
    onCommand: (BooksCommand) -> Unit,
    onClose: () -> Unit,
) {
    val title = stringResource(R.string.browse_books_view_options)
    val compact = currentWindowClass() == WindowClass.Compact
    AppBottomSheet(title, onClose) {
        Column(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = GatunoSpacing.lg, vertical = GatunoSpacing.sm),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
        ) {
            SheetTitle(title)
            Choice(R.string.browse_books_view_layout) { LayoutChoice(layout.mode, onCommand, it) }
            if (compact) Choice(R.string.browse_books_view_columns) { ColumnsChoice(layout, onCommand, it) }
        }
    }
}

/** A caption over a segmented control; the control is a radio group of that name. */
@Composable
private fun Choice(
    caption: Int,
    control: @Composable (Modifier) -> Unit,
) {
    val name = stringResource(caption)
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        Text(name, style = MaterialTheme.typography.labelMedium, color = LocalGatunoColors.current.textSecondary)
        val shape = RoundedCornerShape(GatunoRadius.md)
        control(
            Modifier
                .clip(shape)
                .background(MaterialTheme.colorScheme.surfaceContainerHighest)
                .border(1.dp, MaterialTheme.colorScheme.outline, shape)
                .selectableGroup()
                .semantics { contentDescription = name },
        )
    }
}

private class LayoutOption(
    val mode: BrowseLayoutMode,
    val icon: ImageVector,
    val label: Int,
)

private val LayoutOptions =
    listOf(
        LayoutOption(BrowseLayoutMode.GRID, BrowseIcons.Grid, R.string.browse_books_view_grid),
        LayoutOption(BrowseLayoutMode.ROWS, BrowseIcons.Rows, R.string.browse_books_view_list),
        LayoutOption(BrowseLayoutMode.COVER_ONLY, BrowseIcons.Covers, R.string.browse_books_view_cover),
    )

@Composable
private fun LayoutChoice(
    current: BrowseLayoutMode,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(modifier) {
        LayoutOptions.forEach { option ->
            IconSegment(
                icon = option.icon,
                label = stringResource(option.label),
                chosen = option.mode == current,
                onChoose = { onCommand(BooksCommand.Mode(option.mode)) },
            )
        }
    }
}

@Composable
private fun ColumnsChoice(
    layout: BrowseLayout,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(modifier.fillMaxWidth()) {
        for (columns in 1..MOST_COLUMNS) {
            TextSegment(
                text = columns.toString(),
                chosen = columns == layout.columns.toInt(),
                onChoose = { onCommand(BooksCommand.Columns(columns)) },
                modifier = Modifier.weight(1f),
            )
        }
    }
}
