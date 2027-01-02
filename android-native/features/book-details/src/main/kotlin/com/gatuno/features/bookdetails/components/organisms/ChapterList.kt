package com.gatuno.features.bookdetails.components.organisms

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.Dp
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsContent
import com.gatuno.core.ffi.BookDetailsOrder
import com.gatuno.core.ffi.BookDetailsPick
import com.gatuno.core.ffi.Destination
import com.gatuno.designsystem.components.ChapterIcons
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.SkeletonBlock
import com.gatuno.designsystem.components.molecules.LoadMoreFooter
import com.gatuno.designsystem.components.molecules.LoadMoreState
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.bookdetails.BookDetailsActions
import com.gatuno.features.bookdetails.BookDetailsCommand
import com.gatuno.features.bookdetails.ChaptersBody
import com.gatuno.features.bookdetails.ChaptersFooter
import com.gatuno.features.bookdetails.DownloadsShown
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.chaptersBodyOf
import com.gatuno.features.bookdetails.components.atoms.ChaptersTab
import com.gatuno.features.bookdetails.components.molecules.ChapterControls
import com.gatuno.features.bookdetails.components.molecules.ChapterRow
import com.gatuno.features.bookdetails.components.molecules.ChapterRowMinHeight
import com.gatuno.features.bookdetails.components.molecules.ChapterRowShape
import com.gatuno.features.bookdetails.components.molecules.NoChapters
import com.gatuno.features.bookdetails.components.molecules.RowDownload
import com.gatuno.features.bookdetails.components.molecules.RowLook
import com.gatuno.features.bookdetails.components.molecules.RowPick
import com.gatuno.features.bookdetails.components.molecules.RowTaps
import com.gatuno.features.bookdetails.components.molecules.SpokenLanguage
import com.gatuno.features.bookdetails.line
import com.gatuno.features.bookdetails.reader
import com.gatuno.features.bookdetails.rememberDownload
import com.gatuno.designsystem.R as DesignR

/** Enough to fill the page, so that the controls stay where they were tapped while the order changes. */
private const val SKELETONS = 14

/** What the list of chapters draws. */
@Immutable
internal class ChaptersContent(
    val details: BookDetailsContent?,
    val downloads: DownloadsShown,
    val rows: RowsMode,
)

/** What the rows have in common: what they say of their language, and whether chapters are picked. */
@Immutable
internal data class RowsMode(
    val spoken: SpokenLanguage,
    val selecting: Boolean,
)

@Composable
internal fun rememberChapters(
    details: BookDetailsContent?,
    downloads: DownloadsShown,
    selecting: Boolean,
): ChaptersContent =
    remember(details, downloads, selecting) {
        val several =
            details
                ?.chapters
                .orEmpty()
                .distinctBy { it.languageCode }
                .size > 1
        val spoken = if (several) SpokenLanguage.Said else SpokenLanguage.Left
        ChaptersContent(details, downloads, RowsMode(spoken, selecting))
    }

/**
 * `App/Organism/Capítulos/Lista`, as items of the list of the page: the tab, the summary of the downloads,
 * the controls, the chapters and what follows them. There are as many items around the chapters whatever
 * they show, so the page keeps its place while the list changes.
 */
internal fun LazyListScope.chapterList(
    chapters: ChaptersContent,
    actions: BookDetailsActions,
) {
    val body = chaptersBodyOf(chapters.details)
    item(key = "tab", contentType = "tab") { ChaptersTab(Modifier.padding(bottom = GatunoSpacing.sm)) }
    item(key = "downloads", contentType = "downloads") { Summary(chapters.downloads, actions, RowGap) }
    item(key = "controls", contentType = "controls") {
        if (chapters.details != null && body != ChaptersBody.NoChapters) {
            val order = { next: BookDetailsOrder -> actions.send(BookDetailsCommand.OrderBy(next)) }
            ChapterControls(chapters.details.order, order, RowGap) {
                if (!chapters.rows.selecting) Select { actions.send(BookDetailsCommand.StartSelection(first = null)) }
            }
        }
    }
    when (body) {
        is ChaptersBody.Listed ->
            items(chapters.details?.chapters.orEmpty(), key = { it.chapterId.value }, contentType = { "chapter" }) {
                Chapter(it, chapters, actions, RowGap)
            }
        ChaptersBody.Loading ->
            items(SKELETONS, contentType = { "skeleton" }) {
                // While the book loads too, its header says it.
                ChapterSkeleton(says = it == 0 && chapters.details != null, RowGap)
            }
        else -> Unit
    }
    item(key = "end", contentType = "end") { End(body) { actions.send(BookDetailsCommand.Retry) } }
}

private val RowGap = Modifier.padding(bottom = GatunoSpacing.sm)

/** The summary of the downloads of the book, when it has any. It alone is drawn again for each file. */
@Composable
private fun Summary(
    downloads: DownloadsShown,
    actions: BookDetailsActions,
    modifier: Modifier = Modifier,
) {
    val strip by remember(downloads) { derivedStateOf { downloads.book.strip } }
    strip?.let {
        DownloadSummary(
            strip = it,
            onOpen = { actions.open(Destination.Library) },
            onAction = { action -> actions.send(BookDetailsCommand.OnBook(action)) },
            modifier = modifier,
        )
    }
}

@Composable
private fun Select(onClick: () -> Unit) {
    AppTextButton(
        label = ButtonLabel(stringResource(R.string.book_details_books_select), ChapterIcons.Select),
        onClick = onClick,
    )
}

/** A chapter before it is known. One of them says "Loading" to a screen reader. */
@Composable
private fun ChapterSkeleton(
    says: Boolean,
    modifier: Modifier = Modifier,
) {
    val loading = stringResource(DesignR.string.common_loading)
    Box(modifier.clearAndSetSemantics { if (says) contentDescription = loading }) {
        SkeletonBlock(Dp.Infinity, ChapterRowMinHeight, Modifier.fillMaxWidth().clip(ChapterRowShape))
    }
}

/** Each change of the state brings new records; the row gets a value that is equal to the last one. */
@Composable
private fun Chapter(
    chapter: BookDetailsChapter,
    chapters: ChaptersContent,
    actions: BookDetailsActions,
    modifier: Modifier = Modifier,
) {
    val line = remember(chapter) { chapter.line() }
    val reader = remember(chapter) { chapter.reader() }
    val now = rememberDownload(chapters.downloads, chapter.chapterId)
    val download =
        remember(now, actions) { RowDownload(now::value) { actions.tap(chapter.chapterId, it) } }
    val pick = if (chapters.rows.selecting) chapter.pick.inSelection() else RowPick.Reading
    val id = chapter.chapterId
    val selectable = chapter.pick != BookDetailsPick.UNAVAILABLE
    val taps =
        remember(id, reader, selectable, actions) {
            RowTaps(
                open = { actions.open(reader) },
                select = { actions.send(BookDetailsCommand.StartSelection(id)) }.takeIf { selectable },
                toggle = { actions.send(BookDetailsCommand.Toggle(id)) },
            )
        }
    ChapterRow(line, RowLook(chapters.rows.spoken, pick), taps, download, modifier)
}

private fun BookDetailsPick.inSelection(): RowPick =
    when (this) {
        BookDetailsPick.UNAVAILABLE -> RowPick.Unpickable
        BookDetailsPick.UNPICKED -> RowPick.Unpicked
        BookDetailsPick.PICKED -> RowPick.Picked
    }

/** What follows the last chapter, or stands where there is none. */
@Composable
private fun End(
    body: ChaptersBody,
    onRetry: () -> Unit,
) {
    val message = body.message
    when {
        body == ChaptersBody.NoChapters -> NoChapters()
        body == ChaptersBody.Listed(ChaptersFooter.Loading) -> LoadMoreFooter(LoadMoreState.Loading)
        message != null -> LoadMoreFooter(LoadMoreState.Failed(stringResource(message), onRetry))
    }
}

/**
 * Why the list is not whole. Retry asks the server for the page that got no answer; after an error of the
 * server, and for a saved list, it asks for the list from its first page.
 */
@get:StringRes
private val ChaptersBody.message: Int?
    get() =
        when (this) {
            ChaptersBody.Failed -> R.string.book_details_chapters_failed
            ChaptersBody.NoneSaved -> R.string.book_details_no_saved_chapters
            ChaptersBody.Listed(ChaptersFooter.Failed) -> R.string.book_details_more_chapters_failed
            ChaptersBody.Listed(ChaptersFooter.EndOfSaved) -> R.string.book_details_end_of_saved_chapters
            else -> null
        }
