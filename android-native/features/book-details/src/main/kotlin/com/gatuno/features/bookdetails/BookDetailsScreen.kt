package com.gatuno.features.bookdetails

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ids.BookId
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
    val shown by viewModel.shown.collectAsState()
    val connection by viewModel.connection.collectAsState()
    // From here, because no screen is composed while the core refuses to open one.
    val ended = shown.state.endedWithItsSession()
    LaunchedEffect(viewModel, ended) { if (ended) viewModel.reopen() }
    val actions =
        remember(viewModel, context.navigator) {
            BookDetailsActions(context.navigator::open, viewModel::send, context.navigator::back)
        }
    BookDetailsPage(pageOf(bookId, shown, connection), actions)
}

/** What a tap does: opens a destination (the app crate decides what shows), sends a command or goes back. */
@Immutable
internal class BookDetailsActions(
    val open: (Destination) -> Unit,
    val send: (BookDetailsCommand) -> Unit,
    val back: () -> Unit,
)
