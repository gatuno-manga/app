package com.gatuno.features.bookdetails

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import com.gatuno.core.ffi.BookDetailsTap
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ids.BookId
import com.gatuno.core.ids.ChapterId
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.BookDetailsRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.bookdetails.components.templates.BookDetailsPage

/** The details of [bookId]: the ViewModel of its back-stack entry and the page. */
@Composable
fun BookDetailsScreen(
    bookId: BookId,
    context: ScreenContext,
) {
    val viewModel = screenViewModel<BookDetailsRoute, BookDetailsViewModel>(context.core, ::BookDetailsViewModel)
    val shown = viewModel.shown.collectAsState()
    val connection by viewModel.connection.collectAsState()
    // From here, because no screen is composed while the core refuses to open one.
    val ended by remember(shown) { derivedStateOf { shown.value.state.endedWithItsSession() } }
    val over = rememberOver(shown, ended, viewModel)
    val actions =
        remember(viewModel, context.navigator) {
            BookDetailsActions(
                open = context.navigator::open,
                send = viewModel::send,
                back = context.navigator::back,
                options = over::options,
                overlay = over::book,
            )
        }
    val page by rememberPage(bookId, shown, connection)
    BookDetailsPage(page, remember(shown) { DownloadsShown(shown) }, over.now, actions)
}

/** What is over the page, which is there again after the process was recreated. */
@Stable
internal class OverState(
    private val chapter: MutableState<String?>,
    private val overlay: MutableState<BookOverlay?>,
) {
    val now: PageOver get() = PageOver(chapter.value?.let(::ChapterId), overlay.value)

    fun options(id: ChapterId?) {
        chapter.value = id?.value
    }

    fun book(next: BookOverlay?) {
        overlay.value = next
    }
}

/**
 * What is over the page, and the selection, which the saved state keeps too. When the session of the object
 * [ended] what is over the page is forgotten, and the book is opened again.
 */
@Suppress("StateParam") // Read late on purpose.
@Composable
private fun rememberOver(
    shown: State<ShownDetails>,
    ended: Boolean,
    viewModel: BookDetailsViewModel,
): OverState {
    val chapter = rememberSaveable { mutableStateOf<String?>(null) }
    val overlay = rememberSaveable { mutableStateOf<BookOverlay?>(null) }
    val over = remember(chapter, overlay) { OverState(chapter, overlay) }
    KeepSelection(shown, viewModel::send)
    LaunchedEffect(viewModel, ended) {
        if (ended) {
            over.options(null)
            over.book(null)
            viewModel.reopen()
        }
    }
    return over
}

/** What is over the page: a sheet or the question of a delete. */
internal enum class BookOverlay { Options, DeleteSelection, DeleteAll, Language }

/** [chapter] is the one whose options are open, and [book] what is over the page for the whole book. */
@Immutable
internal data class PageOver(
    val chapter: ChapterId? = null,
    val book: BookOverlay? = null,
)

/** What the page draws. It is another one only when more than the downloads changed. */
@Suppress("StateParam") // Read in derivedStateOf only.
@Composable
internal fun rememberPage(
    bookId: BookId,
    shown: State<ShownDetails>,
    connection: Connection?,
): State<PageContent> =
    remember(bookId, shown, connection) { derivedStateOf { pageOf(bookId, shown.value, connection) } }

/**
 * What a tap does: opens a destination (the app crate decides what shows), sends a command, goes back,
 * opens the options of a chapter or what is over the page for the book; null closes them.
 */
@Immutable
internal data class BookDetailsActions(
    val open: (Destination) -> Unit,
    val send: (BookDetailsCommand) -> Unit,
    val back: () -> Unit,
    val options: (ChapterId?) -> Unit,
    val overlay: (BookOverlay?) -> Unit,
) {
    /** What a tap on the download indicator of [chapter] does (`DOWN-C1`). */
    fun tap(
        chapter: ChapterId,
        tap: BookDetailsTap,
    ) = when (tap) {
        is BookDetailsTap.Ask -> send(BookDetailsCommand.Act(chapter, tap.action))
        is BookDetailsTap.FailedOptions, is BookDetailsTap.DoneOptions -> options(chapter)
    }
}
