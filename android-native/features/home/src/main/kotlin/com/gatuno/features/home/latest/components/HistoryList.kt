package com.gatuno.features.home.latest.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.LatestRead
import com.gatuno.core.ffi.LatestReadsMore
import com.gatuno.core.ffi.LatestReadsState
import com.gatuno.core.ffi.LatestReadsViewer
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.molecules.LoadMoreFooter
import com.gatuno.designsystem.components.molecules.LoadMoreState
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.home.R
import com.gatuno.features.home.latest.chapterText
import com.gatuno.features.home.latest.dayText
import com.gatuno.features.home.latest.whenText
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.first
import com.gatuno.designsystem.R as DesignR

/** The widest the column is (DESIGN.md, "Reading history and grouped chapters (#1043)"). */
private val ColumnWidth = 720.dp

/** How many rows before the end the older days are asked for. */
private const val AHEAD = 5
private const val SKELETONS = 4

/** What a tap of the history does: opens a destination, and asks for more of the list. */
@Immutable
internal class HistoryActions(
    val open: (Destination) -> Unit,
    val older: () -> Unit,
    val retry: () -> Unit,
)

/**
 * `App/Organism/Histórico/Lista`: the entries under the heading of their day, [today] being the day
 * it is. A guest is told first that the history is of this device.
 */
@Composable
internal fun HistoryList(
    state: LatestReadsState,
    today: Long,
    actions: HistoryActions,
    bottom: Dp,
    modifier: Modifier = Modifier,
) {
    val list = rememberLazyListState()
    OlderNearTheEnd(list, state, actions.older)
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        LazyColumn(
            modifier = Modifier.widthIn(max = ColumnWidth).fillMaxSize(),
            state = list,
            contentPadding = listPadding(bottom),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        ) {
            if (state.viewer == LatestReadsViewer.GUEST) {
                item(key = "guest") { GuestNote(signIn = { actions.open(Destination.SignIn(null)) }) }
            }
            entries(state.reads, today, actions)
            if (state.more == LatestReadsMore.FAILED) {
                item(key = "older failed") { OlderFailed(actions.retry) }
            }
        }
    }
}

private fun listPadding(bottom: Dp) =
    PaddingValues(
        start = GatunoSpacing.lg,
        end = GatunoSpacing.lg,
        top = GatunoSpacing.sm,
        bottom = GatunoSpacing.lg + bottom,
    )

/** A heading before the first entry of each day. Its key is that entry, which no other one has. */
private fun LazyListScope.entries(
    reads: List<LatestRead>,
    today: Long,
    actions: HistoryActions,
) {
    reads.forEachIndexed { index, read ->
        if (index == 0 || reads[index - 1].epochDay != read.epochDay) {
            item(key = "day ${read.chapterId.value}") { DayHeading(dayText(read.epochDay, today)) }
        }
        item(key = read.chapterId.value) { Entry(read, actions) }
    }
}

@Composable
private fun Entry(
    read: LatestRead,
    actions: HistoryActions,
) {
    val title = read.title
    val texts =
        if (title == null) {
            HistoryTexts(
                stringResource(R.string.home_latest_reads_unsaved_title),
                stringResource(R.string.home_latest_reads_unsaved_note),
                read.whenText(),
            )
        } else {
            HistoryTexts(title, read.chapterText(), read.whenText())
        }
    val book =
        title?.let {
            BookButton(stringResource(R.string.home_latest_reads_open_book, it)) {
                actions.open(Destination.BookDetails(read.bookId))
            }
        }
    val cover = read.cover?.let { ImageResource.Cover(read.bookId, it) }
    val chapter = Destination.Reader(read.chapterId, null)
    HistoryRow(cover, texts, onClick = { actions.open(chapter) }, book = book)
}

@Composable
private fun GuestNote(
    signIn: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = stringResource(R.string.home_latest_reads_guest_note),
            modifier = Modifier.weight(1f),
            style = MaterialTheme.typography.bodySmall,
            color = LocalGatunoColors.current.textSecondary,
        )
        AppTextButton(
            label = ButtonLabel(stringResource(R.string.home_latest_reads_sign_in)),
            onClick = signIn,
            tone = AppTextButtonTone.Primary,
        )
    }
}

@Composable
private fun OlderFailed(retry: () -> Unit) {
    LoadMoreFooter(LoadMoreState.Failed(stringResource(R.string.home_latest_reads_load_failed), retry))
}

/** Asks once for the older days each time the end of the entries comes near. */
@Composable
private fun OlderNearTheEnd(
    list: LazyListState,
    state: LatestReadsState,
    older: () -> Unit,
) {
    val ask by rememberUpdatedState(older)
    val more = state.more == LatestReadsMore.OLDER
    LaunchedEffect(list, more, state.reads.size) {
        if (more) {
            snapshotFlow {
                val shown = list.layoutInfo
                val last = shown.visibleItemsInfo.lastOrNull()
                last != null && last.index >= shown.totalItemsCount - AHEAD
            }.filter { it }.first()
            ask()
        }
    }
}

/** The rows of the first read: one item for a screen reader, which says the history is loading. */
@Composable
internal fun HistorySkeleton(modifier: Modifier = Modifier) {
    val loading = stringResource(DesignR.string.common_loading)
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Column(
            modifier =
                Modifier
                    .widthIn(max = ColumnWidth)
                    .fillMaxWidth()
                    .padding(horizontal = GatunoSpacing.lg)
                    .clearAndSetSemantics { contentDescription = loading },
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        ) {
            repeat(SKELETONS) { HistoryRowSkeleton() }
        }
    }
}
