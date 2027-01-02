package com.gatuno.features.bookdetails.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsChapterKind
import com.gatuno.core.ffi.BookDetailsTap
import com.gatuno.designsystem.book.chapterNumberText
import com.gatuno.designsystem.components.ChapterIcons
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.bookdetails.ChapterDownload
import com.gatuno.features.bookdetails.ChapterLine
import com.gatuno.features.bookdetails.ChapterMark
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.components.atoms.DownloadIndicator
import com.gatuno.features.bookdetails.components.atoms.DownloadTarget
import com.gatuno.features.bookdetails.components.atoms.LanguageFlag
import com.gatuno.features.bookdetails.components.atoms.PickMark
import com.gatuno.features.bookdetails.heading
import com.gatuno.features.bookdetails.languageTitle
import com.gatuno.features.bookdetails.opens

internal val ChapterRowMinHeight = 72.dp
internal val ChapterRowShape = RoundedCornerShape(GatunoRadius.lg)
private val RowPadding =
    PaddingValues(start = 14.dp, end = GatunoSpacing.xs, top = GatunoSpacing.sm, bottom = GatunoSpacing.sm)
private val KindIconSize = 16.dp
private val PickedBorder = 2.dp
private const val TITLE_LINES = 2

/** `color/text` at 72%: what matters less, legible in every theme. */
internal const val QUIET_ALPHA = 0.72f
private const val UNAVAILABLE_ALPHA = 0.38f

/** Whether a screen reader says the language of a chapter: only a book with several needs it. */
internal enum class SpokenLanguage { Said, Left }

/**
 * How a row stands while chapters are picked: [Reading] outside the selection, and in it [Picked],
 * [Unpicked] or [Unpickable], as a chapter with no download that the server has not ready.
 */
internal enum class RowPick { Reading, Picked, Unpicked, Unpickable }

/** How a row looks: whether it says the language of its chapter, and where it stands in the selection. */
@Immutable
internal data class RowLook(
    val spoken: SpokenLanguage,
    val pick: RowPick,
)

/**
 * What a row does: opens its chapter, starts the selection with it or picks it. Only a chapter that opens
 * takes the long press, and one of those can always be picked.
 */
@Immutable
internal class RowTaps(
    val open: () -> Unit,
    val select: () -> Unit,
    val toggle: () -> Unit,
)

/**
 * `Core/Molecule/Capítulo/Item`: a chapter, how far it was read and what opens it. The row is one item
 * for a screen reader. A chapter the server has not processed is disabled, and says why (`BOOK-C15`).
 * The indicator of its [download] is an item of its own, and its state is beside the reading state in words.
 *
 * A long press starts the selection (`BOOK-C17`). While chapters are picked the row is a checkbox and the
 * indicator is only drawn.
 */
@Composable
internal fun ChapterRow(
    chapter: ChapterLine,
    look: RowLook,
    taps: RowTaps,
    download: RowDownload,
    modifier: Modifier = Modifier,
) {
    val pick = look.pick
    Row(
        modifier = modifier.fillMaxWidth().rowSurface(pick == RowPick.Picked).tapping(chapter, pick, taps),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
            TitleLine(chapter, look)
            ChapterStateLine(chapter.mark, download.now)
        }
        Indicator(chapter, download, tappable = pick == RowPick.Reading)
    }
}

/** The download of a row: [now] is read by what draws it alone, as it changes with every file. */
@Immutable
internal class RowDownload(
    val now: () -> ChapterDownload,
    val onTap: (BookDetailsTap) -> Unit,
)

/** The room stays with no indicator in a chapter that opens, so that the titles of the list end alike. */
@Composable
private fun Indicator(
    chapter: ChapterLine,
    download: RowDownload,
    tappable: Boolean,
) {
    val (state, tap) = download.now()
    val name = chapter.indicatorName()
    when {
        tap != null -> {
            val onTap = { download.onTap(tap) }
            DownloadIndicator(state, tap, name, onTap.takeIf { tappable })
        }
        chapter.mark.opens -> Spacer(Modifier.size(DownloadTarget))
    }
}

/** Several rows of a group have the number: the language tells their indicators apart. */
@Composable
private fun ChapterLine.indicatorName(): String {
    val number = stringResource(R.string.book_details_books_chapter_label, chapterNumberText(index))
    if (!grouped) return number
    val language = languageTitle(language, LocalConfiguration.current.locales[0])
    return stringResource(R.string.book_details_chapter_of_language, number, language)
}

@Composable
private fun Modifier.rowSurface(picked: Boolean): Modifier {
    val colors = LocalGatunoColors.current
    val fill = if (picked) Modifier.background(colors.primary15) else Modifier
    val border = if (picked) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline
    return heightIn(min = ChapterRowMinHeight)
        .clip(ChapterRowShape)
        .background(colors.secondary60)
        .then(fill)
        .border(if (picked) PickedBorder else 1.dp, border, ChapterRowShape)
}

@Composable
private fun Modifier.tapping(
    chapter: ChapterLine,
    pick: RowPick,
    taps: RowTaps,
): Modifier {
    val target = if (pick == RowPick.Reading) opening(chapter.mark, taps) else picking(pick, taps)
    return target.padding(RowPadding)
}

/** A button, or a disabled item with the reason as its state. */
@Composable
private fun Modifier.opening(
    mark: ChapterMark,
    taps: RowTaps,
): Modifier {
    val reason =
        when (mark) {
            ChapterMark.Processing -> R.string.book_details_scraping_status_process_warning
            ChapterMark.ProcessingFailed -> R.string.book_details_scraping_status_error_warning
            else ->
                return combinedClickable(
                    role = Role.Button,
                    onLongClickLabel = stringResource(R.string.book_details_books_select),
                    onLongClick = taps.select,
                    onClick = taps.open,
                )
        }
    val text = stringResource(reason)
    return semantics(mergeDescendants = true) {
        disabled()
        stateDescription = text
    }
}

/** A checkbox, or a disabled item when no action fits the chapter. */
private fun Modifier.picking(
    pick: RowPick,
    taps: RowTaps,
): Modifier =
    if (pick == RowPick.Unpickable) {
        semantics(mergeDescendants = true) { disabled() }
    } else {
        toggleable(value = pick == RowPick.Picked, role = Role.Checkbox, onValueChange = { taps.toggle() })
    }

@Composable
private fun TitleLine(
    chapter: ChapterLine,
    look: RowLook,
    modifier: Modifier = Modifier,
) {
    val title = chapter.heading()
    Row(
        modifier = modifier.alpha(if (chapter.mark.opens) 1f else UNAVAILABLE_ALPHA),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        // `App/Molecule/Capítulo/Item`, State=Selected: the box leads the title; one that cannot be picked has none.
        if (look.pick == RowPick.Picked || look.pick == RowPick.Unpicked) PickMark(look.pick == RowPick.Picked)
        LanguageFlag(chapter.language)
        Icon(chapter.kind.icon, null, Modifier.size(KindIconSize), LocalGatunoColors.current.textSecondary)
        Text(
            text = title,
            modifier = Modifier.weight(1f).then(spokenTitle(title, chapter, look.spoken)),
            style = MaterialTheme.typography.bodyMedium,
            color = titleColor(chapter.mark),
            maxLines = TITLE_LINES,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** The title says itself; the language is added to it when it is [spoken] and the title is not it. */
@Composable
private fun spokenTitle(
    title: String,
    chapter: ChapterLine,
    spoken: SpokenLanguage,
): Modifier {
    val language = languageTitle(chapter.language, LocalConfiguration.current.locales[0])
    if (spoken == SpokenLanguage.Left || title == language) return Modifier
    val said = stringResource(R.string.book_details_chapter_of_language, title, language)
    return Modifier.semantics { contentDescription = said }
}

/** What was read steps back. */
@Composable
private fun titleColor(mark: ChapterMark): Color {
    val done = mark == ChapterMark.Read || mark == ChapterMark.Completed
    val text = MaterialTheme.colorScheme.onSurface
    return if (done) text.copy(alpha = QUIET_ALPHA) else text
}

private val BookDetailsChapterKind.icon: ImageVector
    get() =
        when (this) {
            BookDetailsChapterKind.IMAGE -> ChapterIcons.Pictures
            BookDetailsChapterKind.DOCUMENT -> ChapterIcons.Document
            BookDetailsChapterKind.TEXT -> ChapterIcons.Text
        }
