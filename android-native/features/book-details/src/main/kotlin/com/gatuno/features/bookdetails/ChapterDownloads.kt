package com.gatuno.features.bookdetails

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import com.gatuno.core.ffi.AutomaticDownload
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsContent
import com.gatuno.core.ffi.BookDetailsDownload
import com.gatuno.core.ffi.BookDetailsDownloadAll
import com.gatuno.core.ffi.BookDetailsDownloads
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.BookDetailsTap
import com.gatuno.core.ids.ChapterId

private const val WHOLE = 100L

/** The download of a chapter, and what a tap on its indicator does; null when it has no indicator. */
@Immutable
internal data class ChapterDownload(
    val state: BookDetailsDownload,
    val tap: BookDetailsTap?,
)

private val Absent = ChapterDownload(BookDetailsDownload.NotDownloaded, tap = null)

/** What the downloads of a book change, which is many times a second while one runs. */
@Immutable
internal data class BookDownloads(
    val chapters: Map<ChapterId, ChapterDownload>,
    val book: BookDetailsDownloads,
)

/** The downloads of a book that has none, and what stands in a state they were taken out of. */
private val NoDownloads =
    BookDetailsDownloads(
        strip = null,
        selection = null,
        downloadAll = BookDetailsDownloadAll.AVAILABLE,
        removal = null,
        automatic = AutomaticDownload.DISABLED,
        notice = null,
    )

internal fun BookDetailsState.downloads(): BookDownloads {
    val content = (this as? BookDetailsState.Loaded)?.content ?: return BookDownloads(emptyMap(), NoDownloads)
    return BookDownloads(
        chapters = content.chapters.associate { it.chapterId to ChapterDownload(it.download, it.tap) },
        book = content.downloads,
    )
}

/**
 * The state without its downloads, so that it is equal to the one before while only they change. It is
 * [last] then, the same object, and nothing that draws it runs again.
 */
internal fun BookDetailsState.withoutDownloads(last: BookDetailsState?): BookDetailsState {
    val quiet = if (this is BookDetailsState.Loaded) BookDetailsState.Loaded(content.withoutDownloads()) else this
    return if (quiet == last) last else quiet
}

private fun BookDetailsContent.withoutDownloads(): BookDetailsContent =
    copy(chapters = chapters.map { it.withoutDownload() }, downloads = NoDownloads)

private fun BookDetailsChapter.withoutDownload(): BookDetailsChapter = copy(download = Absent.state, tap = Absent.tap)

/**
 * The downloads on screen. They are read where they are drawn, each chapter its own, so that a file
 * that arrives composes one indicator and one text again and not the list (`BOOK-C16`).
 */
@Stable
internal class DownloadsShown(
    private val shown: State<ShownDetails>,
) {
    val book: BookDetailsDownloads get() = shown.value.downloads.book

    /** The download of [chapter] now. Read it in a [rememberDownload], never in a composition. */
    fun of(chapter: ChapterId): ChapterDownload = shown.value.downloads.chapters[chapter] ?: Absent
}

/** The download of [chapter], which changes only when that one does. */
@Composable
internal fun rememberDownload(
    downloads: DownloadsShown,
    chapter: ChapterId,
): State<ChapterDownload> = remember(downloads, chapter) { derivedStateOf { downloads.of(chapter) } }

/** The files that arrived, of 100; 0 until the files are known. */
internal val BookDetailsDownload.Running.percent: Int
    get() = if (planned == 0u) 0 else (finished.toLong() * WHOLE / planned.toLong()).toInt()
