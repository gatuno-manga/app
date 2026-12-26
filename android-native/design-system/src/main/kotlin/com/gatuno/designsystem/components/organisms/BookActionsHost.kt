package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.layout.Box
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.R
import com.gatuno.designsystem.book.BookActions
import com.gatuno.designsystem.book.BookActionsNotice
import com.gatuno.designsystem.book.openingFrom
import com.gatuno.designsystem.components.molecules.AppSnackbarHost

/**
 * The quick actions of the book cards in [content] (#611): the sheet that [actions] has open, and what
 * there is to say of a download. [onOpen] opens the details of a book, as a tap on its card does.
 *
 * The sheet has a window of its own, over everything of the app, so it is drawn only while the screen
 * is started: the shell holds a screen under the lock cover back, and the sheet is there again after it.
 * It holds a tab that is not shown back too, so what there is to say waits for the return to it.
 */
@Composable
fun BookActionsHost(
    actions: BookActions,
    onOpen: (BookId) -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val open by actions.open.collectAsState()
    val lifecycle by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    val started = lifecycle.isAtLeast(Lifecycle.State.STARTED)
    Box(modifier) {
        content()
        if (started) Notices(actions, Modifier.align(Alignment.BottomCenter))
    }
    open?.takeIf { started }?.let { sheet ->
        val card = sheet.book.card
        val choices =
            BookActionsChoices(
                open = openingFrom(card.spot, card.cover) { actions.take()?.let { onOpen(it.id) } },
                download = actions::download,
                close = actions::close,
            )
        BookActionsSheet(card, sheet.connection, choices)
    }
}

/** Says a notice once. One that is cut short, as this leaves the page, is not told yet. */
@Composable
private fun Notices(
    actions: BookActions,
    modifier: Modifier = Modifier,
) {
    val notice by actions.notice.collectAsState()
    val host = remember { SnackbarHostState() }
    val message = notice?.text()
    LaunchedEffect(message) {
        if (message != null) {
            host.showSnackbar(message, duration = SnackbarDuration.Long)
            actions.noticeTold()
        }
    }
    AppSnackbarHost(host, modifier)
}

@Composable
private fun BookActionsNotice.text(): String =
    when (this) {
        BookActionsNotice.NeedsServer -> stringResource(R.string.book_actions_download_offline)
        BookActionsNotice.Incomplete -> stringResource(R.string.book_actions_download_incomplete)
        is BookActionsNotice.CutShort ->
            stringResource(R.string.book_actions_download_cut_short, listed.toInt(), total.toInt())
    }
