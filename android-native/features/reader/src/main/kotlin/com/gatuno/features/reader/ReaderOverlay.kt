package com.gatuno.features.reader

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderNeighbour
import com.gatuno.designsystem.components.ListIcons
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.theme.gatunoColors
import kotlin.math.roundToInt
import com.gatuno.designsystem.R as DesignR

private val TopBarMin = 56.dp
private val BottomBarMin = 72.dp
private val ItemMin = 64.dp
private val LineHeight = 2.dp
private val IconSize = 24.dp
private const val DISABLED_ALPHA = 0.38f

/** Where the reader is in a chapter that has pages: [page] from 0, of [total]. */
internal data class PagePosition(
    val page: Int,
    val total: Int,
) {
    val number: Int get() = page + 1
    val percent: Int get() = (number * PERCENT.toDouble() / total).roundToInt()
    val fraction: Float get() = number.toFloat() / total

    companion object {
        private const val PERCENT = 100

        /**
         * The position in [chapter], at [reported] or at the page it opened with; `null` for a
         * chapter that has no pages.
         */
        fun of(
            chapter: ReaderChapter,
            reported: Int?,
        ): PagePosition? {
            val total = chapter.pages.size
            if (total == 0) return null
            return PagePosition((reported ?: chapter.startPage.toInt()).coerceIn(0, total - 1), total)
        }
    }
}

/** Whether the bars show, and where they say the reader is. */
internal data class Bars(
    val visible: Boolean,
    val position: PagePosition?,
)

/**
 * The bars over every reader (`READ-C9` to `READ-C11`). While not [visible] they are not composed,
 * so a screen reader does not find them (`READ-A6`). They draw plain state and call [actions].
 * [notice] is over the bottom bar, or at the bottom of the screen while there is none, so that it
 * covers no control of theirs.
 */
@Composable
internal fun ReaderOverlay(
    bars: Bars,
    chapter: ReaderChapter,
    actions: ReaderActions,
    notice: @Composable () -> Unit = {},
) {
    val (visible, position) = bars
    Box(Modifier.fillMaxSize()) {
        AnimatedVisibility(visible, Modifier.align(Alignment.TopCenter), fadeIn(), fadeOut()) {
            ReaderTopBar(chapter, position, actions.onBack)
        }
        Column(Modifier.align(Alignment.BottomCenter), horizontalAlignment = Alignment.CenterHorizontally) {
            val bottom = barInsets().only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal)
            Box(if (visible) Modifier else Modifier.windowInsetsPadding(bottom)) { notice() }
            AnimatedVisibility(visible, enter = fadeIn(), exit = fadeOut()) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    if (position != null && chapter.contentType == ReaderContentType.IMAGE) PagePill(position)
                    ReaderBottomBar(chapter, actions)
                }
            }
        }
    }
}

/**
 * Back, the book and chapter titles and the progress line (`READ-C10`). A text chapter says how much
 * was read before its title, in place of the pill of an image chapter (#476).
 */
@Composable
private fun ReaderTopBar(
    chapter: ReaderChapter,
    position: PagePosition?,
    onBack: () -> Unit,
) {
    val title = chapterLine(chapter, position)
    val book = chapter.bookTitle?.takeIf { it.isNotBlank() }
    // A panel over the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(color = MaterialTheme.colorScheme.background, contentColor = MaterialTheme.colorScheme.onBackground) {
        Column(
            Modifier.fillMaxWidth().windowInsetsPadding(
                barInsets().only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal),
            ),
        ) {
            Row(
                Modifier.heightIn(min = TopBarMin).padding(horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                AppIconButton(ShellIcons.Back, stringResource(DesignR.string.error_back), onBack)
                Column(Modifier.weight(1f).padding(horizontal = 8.dp, vertical = 4.dp)) {
                    BarLine(book ?: title, primary = true)
                    if (book != null) BarLine(title, primary = false)
                }
            }
            if (position != null) ProgressLine(position)
        }
    }
}

@Composable
private fun BarLine(
    text: String,
    primary: Boolean,
) {
    Text(
        text,
        style = if (primary) MaterialTheme.typography.titleSmall else MaterialTheme.typography.bodySmall,
        color = if (primary) LocalContentColor.current else gatunoColors().textMuted,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

/** A screen reader reads it as the percentage of the chapter (`READ-A6`). */
@Composable
private fun ProgressLine(position: PagePosition) {
    val spoken = stringResource(R.string.reader_reading_progress, position.percent)
    Box(
        Modifier
            .fillMaxWidth()
            .height(LineHeight)
            .background(MaterialTheme.colorScheme.outlineVariant)
            .semantics {
                contentDescription = spoken
                progressBarRangeInfo = ProgressBarRangeInfo(position.fraction, 0f..1f)
            },
    ) {
        Box(Modifier.fillMaxWidth(position.fraction).fillMaxHeight().background(MaterialTheme.colorScheme.primary))
    }
}

/** "Page 12 of 19 · 63%" over the bottom bar (`READ-C11`). */
@Composable
private fun PagePill(position: PagePosition) {
    // A panel over the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(
        shape = CircleShape,
        color = MaterialTheme.colorScheme.background,
        contentColor = MaterialTheme.colorScheme.onBackground,
        modifier = Modifier.padding(bottom = 8.dp),
    ) {
        Text(
            stringResource(R.string.reader_reading_page_progress, position.number, position.total, position.percent),
            style = MaterialTheme.typography.labelMedium,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
        )
    }
}

/** Previous and Next chapter (`READ-C11`), with the settings of a text chapter between them. */
@Composable
private fun ReaderBottomBar(
    chapter: ReaderChapter,
    actions: ReaderActions,
) {
    // A panel over the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(color = MaterialTheme.colorScheme.background, contentColor = MaterialTheme.colorScheme.onBackground) {
        Column(Modifier.fillMaxWidth()) {
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            Row(
                Modifier
                    .fillMaxWidth()
                    .windowInsetsPadding(
                        barInsets().only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal),
                    ).heightIn(min = BottomBarMin)
                    .padding(horizontal = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                PreviousItem(chapter.previous, actions.onPrevious)
                if (chapter.contentType == ReaderContentType.TEXT) SettingsItem(actions.onOpenSettings)
                NextItem(chapter.next, actions.onNext)
            }
        }
    }
}

@Composable
private fun PreviousItem(
    neighbour: ReaderNeighbour,
    onClick: () -> Unit,
) {
    val label =
        barLabel(
            neighbour,
            R.string.reader_reading_bar_previous,
            R.string.reader_reading_previous_chapter,
            R.string.reader_reading_previous_chapter_not_downloaded,
        )
    val action = onClick.takeIf { neighbour is ReaderNeighbour.Available }
    BarItem(ShellIcons.Back, label, MaterialTheme.colorScheme.onBackground, action)
}

@Composable
private fun NextItem(
    neighbour: ReaderNeighbour,
    onClick: () -> Unit,
) {
    val label =
        barLabel(
            neighbour,
            R.string.reader_reading_bar_next,
            R.string.reader_reading_next_chapter,
            R.string.reader_reading_next_chapter_not_downloaded,
        )
    val action = onClick.takeIf { neighbour is ReaderNeighbour.Available }
    BarItem(ListIcons.Open, label, MaterialTheme.colorScheme.primary, action)
}

/** What an item shows under its icon, and what a screen reader says of it. */
internal data class BarLabel(
    val shown: String,
    val spoken: String,
)

@Composable
private fun barLabel(
    neighbour: ReaderNeighbour,
    shown: Int,
    spoken: Int,
    notDownloaded: Int,
): BarLabel =
    if (neighbour is ReaderNeighbour.NotDownloaded) {
        BarLabel(stringResource(R.string.reader_reading_bar_not_downloaded), stringResource(notDownloaded))
    } else {
        BarLabel(stringResource(shown), stringResource(spoken))
    }

/** An icon over its label, one button with the spoken label; a null [onClick] disables it (`READ-A1`). */
@Composable
internal fun BarItem(
    icon: ImageVector,
    label: BarLabel,
    iconColor: Color,
    onClick: (() -> Unit)?,
) {
    val muted = LocalContentColor.current.copy(alpha = DISABLED_ALPHA)
    Column(
        Modifier
            .widthIn(min = ItemMin)
            .heightIn(min = ItemMin)
            .clickable(enabled = onClick != null, role = Role.Button) { onClick?.invoke() }
            .semantics(mergeDescendants = true) { contentDescription = label.spoken }
            .padding(horizontal = 8.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Icon(icon, null, Modifier.size(IconSize), if (onClick == null) muted else iconColor)
        Text(
            label.shown,
            style = MaterialTheme.typography.labelSmall,
            color = if (onClick == null) muted else LocalContentColor.current,
            textAlign = TextAlign.Center,
        )
    }
}
