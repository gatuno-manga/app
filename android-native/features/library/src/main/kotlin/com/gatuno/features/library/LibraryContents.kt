package com.gatuno.features.library

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.DownloadsAttention
import com.gatuno.core.ffi.DownloadsBook
import com.gatuno.core.ffi.DownloadsContent
import com.gatuno.core.ffi.DownloadsNotice
import com.gatuno.core.ffi.DownloadsNow
import com.gatuno.core.ffi.DownloadsPageState
import com.gatuno.core.ffi.DownloadsRemoval
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.core.ffi.DownloadsSpace
import com.gatuno.core.ids.BookId

/** What the page is as a whole. */
internal enum class LibraryBody { Loading, Failed, Empty, Books }

/*
 * The records of the core are not known to be immutable to the compiler, and a new one that says the same
 * is another object. In these they are compared by what they say, so what did not change is not drawn again.
 */

/** A row of the list. */
@Immutable
internal data class BookLine(
    val book: DownloadsBook,
)

/** The card of the space. */
@Immutable
internal data class SpaceLine(
    val space: DownloadsSpace,
)

/** The card of what runs. */
@Immutable
internal data class NowLine(
    val now: DownloadsNow,
)

/** The card of what failed. */
@Immutable
internal data class AttentionLine(
    val attention: DownloadsAttention,
)

/**
 * The downloads on screen. Each part is read where it is drawn and tells of its own changes only, so a file
 * that arrives draws the card of what runs, the space and at most the row of its book, and not the list.
 */
@Stable
internal class LibraryShown(
    private val state: State<DownloadsPageState>,
) {
    private val content: DownloadsContent? get() = (state.value as? DownloadsPageState.Loaded)?.content

    val body: LibraryBody by derivedStateOf {
        when (val now = state.value) {
            DownloadsPageState.Loading -> LibraryBody.Loading
            DownloadsPageState.Failed -> LibraryBody.Failed
            is DownloadsPageState.Loaded -> if (now.content.books.isEmpty()) LibraryBody.Empty else LibraryBody.Books
        }
    }

    /** A mark of whose downloads are shown; null while none are. */
    val viewer: ULong? by derivedStateOf { content?.viewer }
    val space: SpaceLine? by derivedStateOf { content?.space?.let(::SpaceLine) }
    val now: NowLine? by derivedStateOf { content?.now?.let(::NowLine) }
    val attention: AttentionLine? by derivedStateOf { content?.attention?.let(::AttentionLine) }
    val hasNow: Boolean by derivedStateOf { now != null }
    val hasAttention: Boolean by derivedStateOf { attention != null }
    val books: List<BookLine> by derivedStateOf { content?.books.orEmpty().map(::BookLine) }
    val removal: DownloadsRemoval? by derivedStateOf { content?.removal }
    val notice: DownloadsNotice? by derivedStateOf { content?.notice }

    /** [overlay] over the downloads that are shown now; null when there are none. */
    fun opens(overlay: LibraryOverlay): OpenOverlay? = viewer?.let { OpenOverlay(overlay, it) }

    /** The row of [id] while it has a download. */
    fun book(id: BookId): DownloadsBook? = content?.books?.find { it.bookId == id }
}

/**
 * An [overlay] and the [viewer] it was opened over. It is about the downloads of that user: over those of the
 * next it would ask to delete what nobody asked to delete.
 */
@Immutable
internal data class OpenOverlay(
    val overlay: LibraryOverlay,
    val viewer: ULong,
) {
    /** As it is saved, so that it is there again for the same user after the process was recreated. */
    fun saved(): String = "$viewer ${overlay.saved()}"

    companion object {
        /** The one that [text] was saved of. */
        fun restored(text: String): OpenOverlay? {
            val viewer = text.substringBefore(' ').toULongOrNull() ?: return null
            return LibraryOverlay.restored(text.substringAfter(' '))?.let { OpenOverlay(it, viewer) }
        }
    }
}

/** What lies over the page: a sheet, or a question before a delete. */
@Immutable
internal sealed interface LibraryOverlay {
    /** The actions on every download. */
    data object Options : LibraryOverlay

    /** The sorts. */
    data object Sorts : LibraryOverlay

    /** The actions on the downloads of [id]. */
    data class BookOptions(
        val id: BookId,
    ) : LibraryOverlay

    /** Whether to delete everything. */
    data object DeleteAll : LibraryOverlay

    /** Whether to delete the downloads of [id]. */
    data class DeleteBook(
        val id: BookId,
    ) : LibraryOverlay

    /** Its text in an [OpenOverlay] that is saved. */
    fun saved(): String =
        when (this) {
            is BookOptions -> OPTIONS + id.value
            is DeleteBook -> DELETE + id.value
            else -> toString()
        }

    companion object {
        private const val OPTIONS = "options:"
        private const val DELETE = "delete:"

        /** The overlay that [text] was saved of. */
        fun restored(text: String): LibraryOverlay? =
            when {
                text.startsWith(OPTIONS) -> BookOptions(BookId(text.removePrefix(OPTIONS)))
                text.startsWith(DELETE) -> DeleteBook(BookId(text.removePrefix(DELETE)))
                else -> listOf(Options, Sorts, DeleteAll).find { it.toString() == text }
            }
    }
}

/** What a tap does: opens a destination (the app crate decides what shows), sends a command, or lays something over. */
@Immutable
internal data class LibraryActions(
    val open: (Destination) -> Unit,
    val send: (LibraryCommand) -> Unit,
    val sortBy: (DownloadsSort) -> Unit,
    val overlay: (LibraryOverlay?) -> Unit,
)
