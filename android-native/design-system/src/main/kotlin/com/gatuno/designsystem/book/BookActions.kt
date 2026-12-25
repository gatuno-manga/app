package com.gatuno.designsystem.book

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.BookDownload
import com.gatuno.core.ffi.BookToDownload
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ids.BookId
import com.gatuno.core.ids.UserId
import com.gatuno.core.stream.authState
import com.gatuno.core.stream.globalState
import com.gatuno.designsystem.components.molecules.book.BookSummary
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** The book of a card that was pressed: what the card draws, and how many chapters it is said to have. */
@Immutable
data class PressedBook(
    val id: BookId,
    val card: BookSummary,
    val totalChapters: UInt?,
)

/** The quick-actions sheet that is open: its [book], the [user] it was opened for and the [connection]. */
@Immutable
data class OpenBookActions(
    val book: PressedBook,
    val user: UserId?,
    val connection: Connection,
)

/** What there is to say of a download that was asked for: nothing when it was queued. */
sealed interface BookActionsNotice {
    /** The server does not answer, and a whole book needs it (`DOWN-O2`). */
    data object NeedsServer : BookActionsNotice

    /** The server listed fewer chapters than the book has; those are queued. */
    data class CutShort(
        val listed: UInt,
        val total: UInt,
    ) : BookActionsNotice

    /** Not every chapter is queued, or none. */
    data object Incomplete : BookActionsNotice
}

/**
 * The quick actions of the book cards of one screen (#611). The ViewModel of the screen holds it in
 * its own scope, so an open sheet outlives a rotation, and the screen draws it with
 * `BookActionsHost`.
 *
 * A sheet is of the user it was opened for: it closes when the session changes, and the core is told
 * who asks, so a tap that comes in between downloads nothing for the next user.
 */
@Stable
class BookActions(
    private val core: Core,
    private val scope: CoroutineScope,
) {
    private val opened = MutableStateFlow<OpenBookActions?>(null)
    private val told = MutableStateFlow<BookActionsNotice?>(null)
    private var watch: Job? = null

    /** The open sheet, or null. */
    val open: StateFlow<OpenBookActions?> = opened.asStateFlow()

    /** What to say once, until [noticeTold]. */
    val notice: StateFlow<BookActionsNotice?> = told.asStateFlow()

    /** Opens the sheet of [book], once the core said who is signed in. */
    fun show(book: PressedBook) {
        close()
        watch =
            scope.launch {
                var first: OpenBookActions? = null
                now(book).catch { refusal -> if (refusal !is ErrorCode) throw refusal }.collect { sheet ->
                    val known = first ?: sheet.also { first = it }
                    if (sheet.user == known.user) opened.value = sheet else close()
                }
                // The core tells nothing more, so nothing can be asked of it.
                close()
            }
    }

    /** Closes the sheet; nothing was chosen. */
    fun close() {
        opened.value = null
        watch?.cancel()
        watch = null
    }

    /** Closes the sheet and answers its book, or null when it is closed already: a choice counts once. */
    fun take(): PressedBook? = chosen()?.book

    /**
     * Closes the sheet and downloads its book. The core has the download before this returns, and
     * finishes it also when the screen closes (`Downloads.downloadBook`).
     */
    fun download() {
        val sheet = chosen() ?: return
        val wanted = BookToDownload(sheet.book.id, sheet.user, sheet.book.totalChapters)
        told.value = null
        scope.launch {
            told.value =
                try {
                    core.downloads().downloadBook(wanted).notice()
                } catch (refusal: ErrorCode) {
                    refusal.notice()
                }
        }
    }

    /** The notice was shown. */
    fun noticeTold() {
        told.value = null
    }

    private fun chosen(): OpenBookActions? = opened.value.also { close() }

    private fun now(book: PressedBook): Flow<OpenBookActions> {
        val user = core.session().authState().map { (it as? AuthState.SignedIn)?.userId }
        val connection = core.app().globalState().map { it.connection }
        return combine(user, connection) { who, link -> OpenBookActions(book, who, link) }
    }
}

private fun BookDownload.notice(): BookActionsNotice? =
    when (this) {
        BookDownload.Queued, BookDownload.SessionChanged -> null
        is BookDownload.CutShort -> BookActionsNotice.CutShort(listed, total)
        is BookDownload.Incomplete -> BookActionsNotice.Incomplete
    }

private fun ErrorCode.notice(): BookActionsNotice? =
    when (this) {
        is ErrorCode.Offline -> BookActionsNotice.NeedsServer
        // The shell covers the app, or there is another user now.
        is ErrorCode.ChangingServer, is ErrorCode.SessionEnded -> null
        else -> BookActionsNotice.Incomplete
    }
