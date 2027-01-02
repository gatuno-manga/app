package com.gatuno.features.bookdetails

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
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
    // The id, so that the sheet is there again after the process was recreated.
    var options by rememberSaveable { mutableStateOf<String?>(null) }
    LaunchedEffect(viewModel, ended) {
        if (ended) {
            options = null
            viewModel.reopen()
        }
    }
    val actions =
        remember(viewModel, context.navigator) {
            BookDetailsActions(
                open = context.navigator::open,
                send = viewModel::send,
                back = context.navigator::back,
                options = { options = it?.value },
            )
        }
    val page by rememberPage(bookId, shown, connection)
    BookDetailsPage(page, remember(shown) { DownloadsShown(shown) }, options?.let(::ChapterId), actions)
}

/** What the page draws. It is another one only when more than the downloads changed. */
@Composable
internal fun rememberPage(
    bookId: BookId,
    shown: State<ShownDetails>,
    connection: Connection?,
): State<PageContent> =
    remember(bookId, shown, connection) { derivedStateOf { pageOf(bookId, shown.value, connection) } }

/**
 * What a tap does: opens a destination (the app crate decides what shows), sends a command, goes back, or
 * opens the options of a chapter; null closes them.
 */
@Immutable
internal data class BookDetailsActions(
    val open: (Destination) -> Unit,
    val send: (BookDetailsCommand) -> Unit,
    val back: () -> Unit,
    val options: (ChapterId?) -> Unit,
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
