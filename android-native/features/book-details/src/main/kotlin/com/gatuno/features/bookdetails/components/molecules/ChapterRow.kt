package com.gatuno.features.bookdetails.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsChapterKind
import com.gatuno.designsystem.components.ChapterIcons
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.bookdetails.ChapterLine
import com.gatuno.features.bookdetails.ChapterMark
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.components.atoms.LanguageFlag
import com.gatuno.features.bookdetails.components.atoms.StatusTag
import com.gatuno.features.bookdetails.components.atoms.StatusTone
import com.gatuno.features.bookdetails.heading
import com.gatuno.features.bookdetails.opens
import java.util.Locale

internal val ChapterRowMinHeight = 72.dp
internal val ChapterRowShape = RoundedCornerShape(GatunoRadius.lg)
private val RowPadding =
    PaddingValues(start = 14.dp, end = GatunoSpacing.xs, top = GatunoSpacing.sm, bottom = GatunoSpacing.sm)
private val KindIconSize = 16.dp
private val MarkIconSize = 18.dp
private val EndSlot = 48.dp
private const val TITLE_LINES = 2

/** `color/text` at 72%: what matters less, legible in every theme. */
internal const val QUIET_ALPHA = 0.72f
private const val UNAVAILABLE_ALPHA = 0.38f

/** Whether a screen reader says the language of a chapter: only a book with several needs it. */
internal enum class SpokenLanguage { Said, Left }

/**
 * `Core/Molecule/Capítulo/Item`: a chapter, how far it was read and what opens it. The row is one item
 * for a screen reader. A chapter the server has not processed is disabled, and says why (`BOOK-C15`).
 * A ready one keeps the room of its [download] indicator, which is an item of its own (#579).
 */
@Composable
internal fun ChapterRow(
    chapter: ChapterLine,
    spoken: SpokenLanguage,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
    download: @Composable () -> Unit = {},
) {
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .rowSurface()
                .opening(chapter.mark, onOpen)
                .padding(RowPadding),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
            TitleLine(chapter, spoken)
            MarkLine(chapter.mark)
        }
        if (chapter.mark.opens) Box(Modifier.size(EndSlot), contentAlignment = Alignment.Center) { download() }
    }
}

@Composable
private fun Modifier.rowSurface(): Modifier =
    heightIn(min = ChapterRowMinHeight)
        .clip(ChapterRowShape)
        .background(LocalGatunoColors.current.secondary60)
        .border(1.dp, MaterialTheme.colorScheme.outline, ChapterRowShape)

/** A button, or a disabled item with the reason as its state. */
@Composable
private fun Modifier.opening(
    mark: ChapterMark,
    onOpen: () -> Unit,
): Modifier {
    val reason =
        when (mark) {
            ChapterMark.Processing -> R.string.book_details_scraping_status_process_warning
            ChapterMark.ProcessingFailed -> R.string.book_details_scraping_status_error_warning
            else -> return clickable(role = Role.Button, onClick = onOpen)
        }
    val text = stringResource(reason)
    return semantics(mergeDescendants = true) {
        disabled()
        stateDescription = text
    }
}

@Composable
private fun TitleLine(
    chapter: ChapterLine,
    spoken: SpokenLanguage,
    modifier: Modifier = Modifier,
) {
    val title = chapter.heading()
    Row(
        modifier = modifier.alpha(if (chapter.mark.opens) 1f else UNAVAILABLE_ALPHA),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        LanguageFlag(chapter.language)
        Icon(chapter.kind.icon, null, Modifier.size(KindIconSize), LocalGatunoColors.current.textSecondary)
        Text(
            text = title,
            modifier = Modifier.weight(1f).then(spokenTitle(title, chapter.language, spoken)),
            style = MaterialTheme.typography.bodyMedium,
            color = titleColor(chapter.mark),
            maxLines = TITLE_LINES,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** The title says itself; the language is added to it when it is [spoken]. */
private fun spokenTitle(
    title: String,
    language: String,
    spoken: SpokenLanguage,
): Modifier =
    when (spoken) {
        SpokenLanguage.Said -> Modifier.semantics { contentDescription = "$title, ${languageName(language)}" }
        SpokenLanguage.Left -> Modifier
    }

/** What was read steps back. */
@Composable
private fun titleColor(mark: ChapterMark): Color {
    val done = mark == ChapterMark.Read || mark == ChapterMark.Completed
    val text = MaterialTheme.colorScheme.onSurface
    return if (done) text.copy(alpha = QUIET_ALPHA) else text
}

private fun languageName(code: String): String = Locale.forLanguageTag(code).displayName

private val BookDetailsChapterKind.icon: ImageVector
    get() =
        when (this) {
            BookDetailsChapterKind.IMAGE -> ChapterIcons.Pictures
            BookDetailsChapterKind.DOCUMENT -> ChapterIcons.Document
            BookDetailsChapterKind.TEXT -> ChapterIcons.Text
        }

/** The state is an icon and a text, so that it does not rest on the icon alone. */
@Composable
private fun MarkLine(mark: ChapterMark) {
    val done = MaterialTheme.colorScheme.primary
    when (mark) {
        ChapterMark.Unread ->
            Mark(ChapterIcons.Unread, LocalGatunoColors.current.textSecondary, R.string.book_details_chapter_unread)
        is ChapterMark.Started ->
            Mark(ChapterIcons.Started, done, stringResource(R.string.book_details_chapter_page, mark.page))
        ChapterMark.Read -> Mark(ChapterIcons.Read, done, R.string.book_details_chapter_read)
        ChapterMark.Completed -> Mark(ChapterIcons.Completed, done, R.string.book_details_chapter_completed)
        ChapterMark.Processing ->
            StatusTag(stringResource(R.string.book_details_scraping_status_process), StatusTone.Working)
        ChapterMark.ProcessingFailed ->
            StatusTag(stringResource(R.string.book_details_scraping_status_error), StatusTone.Broken)
    }
}

@Composable
private fun Mark(
    icon: ImageVector,
    tint: Color,
    text: Int,
) = Mark(icon, tint, stringResource(text))

@Composable
private fun Mark(
    icon: ImageVector,
    tint: Color,
    text: String,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        Icon(icon, contentDescription = null, Modifier.size(MarkIconSize), tint)
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurface.copy(alpha = QUIET_ALPHA),
        )
    }
}
