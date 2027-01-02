package com.gatuno.features.bookdetails.components.organisms

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.Dp
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsContent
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
    val spoken: SpokenLanguage,
    val downloads: DownloadsShown,
)

@Composable
internal fun rememberChapters(
    details: BookDetailsContent?,
    downloads: DownloadsShown,
): ChaptersContent =
    remember(details, downloads) {
        val several =
            details
                ?.chapters
                .orEmpty()
                .distinctBy { it.languageCode }
                .size > 1
        ChaptersContent(details, if (several) SpokenLanguage.Said else SpokenLanguage.Left, downloads)
    }

/**
 * `App/Organism/Capítulos/Lista`, as items of the list of the page: the tab, the controls, the chapters
 * and what follows them. There are as many items around the chapters whatever they show, so the page
 * keeps its place while the list changes; the strip of the downloads (#580) goes between the first two.
 */
internal fun LazyListScope.chapterList(
    chapters: ChaptersContent,
    actions: BookDetailsActions,
) {
    val body = chaptersBodyOf(chapters.details)
    item(key = "tab", contentType = "tab") { ChaptersTab(Modifier.padding(bottom = GatunoSpacing.sm)) }
    item(key = "controls", contentType = "controls") {
        if (chapters.details != null && body != ChaptersBody.NoChapters) {
            ChapterControls(chapters.details.order, { actions.send(BookDetailsCommand.OrderBy(it)) }, RowGap)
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
    ChapterRow(line, chapters.spoken, onOpen = { actions.open(reader) }, download, modifier)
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
