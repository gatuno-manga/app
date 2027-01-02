package com.gatuno.features.bookdetails

import androidx.lifecycle.viewModelScope
import com.gatuno.core.ffi.AutomaticDownload
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsFailure
import com.gatuno.core.ffi.BookDetailsOrder
import com.gatuno.core.ffi.BookDetailsScreen
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.BookDetailsStateListener
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ids.BookId
import com.gatuno.core.ids.ChapterId
import com.gatuno.core.ids.UserId
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.globalState
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.BookDetailsRoute
import com.gatuno.featureapi.screen.ScreenHandle
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.scan
import kotlinx.coroutines.flow.stateIn

/**
 * The ViewModel of the details of a book. The object of #449 owns the book, the pages of chapters, the
 * reading marks and the reloads; this only bridges it and closes it with the back-stack entry. The
 * chapter sheets and the selection of #579 and #580 are commands of the same object.
 */
class BookDetailsViewModel(
    core: Core,
    inputs: ScreenInputs<BookDetailsRoute>,
) : ScreenViewModel<BookDetailsRoute>(core, inputs) {
    /** The object shown: another one after the session of the one before ended. */
    private val opened = MutableStateFlow(hold(open()))

    private val first = null.then(opened.value.state.value)

    /** The book, its chapters and what a tap on them opens. */
    @OptIn(ExperimentalCoroutinesApi::class)
    val shown: StateFlow<ShownDetails> =
        opened
            .flatMapLatest { it.state }
            .scan(first) { last, next -> last.then(next) }
            .stateIn(viewModelScope, SharingStarted.Eagerly, first)

    /** Whether the server answers (#571); null until the first value arrives. */
    val connection: StateFlow<Connection?> =
        core
            .app()
            .globalState()
            .map { it.connection }
            .catch { refusal -> if (refusal !is ErrorCode) throw refusal }
            .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    /**
     * Opens the book again for who is there now: an object is of the session it was opened in, and shows
     * nothing after a sign-in, a sign-out or a change of user. While the core refuses, nothing changes.
     */
    fun reopen() =
        command {
            if (shown.value.state.endedWithItsSession()) {
                // Refused here, not in `hold`, which would end this ViewModel.
                val screen = open()
                opened.value = hold(screen)
            }
        }

    internal fun send(command: BookDetailsCommand) = opened.value.command(command.run)

    private fun open(): BookDetailsScreen = core.bookDetails().open(BookId(route.bookId))

    private fun hold(screen: BookDetailsScreen): ScreenHandle<BookDetailsScreen, BookDetailsState> =
        handle(create = { screen }, current = { it.state() }, updates = { it.states() })
}

/** One thing the page asks of the book details object. [run] is the call it stands for. */
internal sealed class BookDetailsCommand(
    val run: BookDetailsScreen.() -> Unit,
) {
    /** The next page of chapters. */
    data object More : BookDetailsCommand({ loadMore() })

    /** The book, or the page of chapters that failed, again. */
    data object Retry : BookDetailsCommand({ retry() })

    /** The chapters in the other order, from the start. */
    class OrderBy(
        val order: BookDetailsOrder,
    ) : BookDetailsCommand({ setOrder(order) })

    /** The chapters of one language alone, or of every one with null. */
    class SetLanguage(
        val language: String?,
    ) : BookDetailsCommand({ setLanguage(language) })

    /** Picks every chapter of the number of [first], or none of them when all are picked. */
    class ToggleGroup(
        val first: ChapterId,
    ) : BookDetailsCommand({ toggleGroup(first) })

    /** [action] for the download of one chapter: the one that was shown, so a second tap changes nothing. */
    class Act(
        val chapter: ChapterId,
        val action: BookDetailsAction,
    ) : BookDetailsCommand({ actOnChapter(chapter, action) })

    /** Starts to pick chapters, with [first] picked: a long press, or the Select button with none. */
    class StartSelection(
        val first: ChapterId?,
    ) : BookDetailsCommand({ startSelection(first) })

    /** Picks [chapter], or no longer. */
    class Toggle(
        val chapter: ChapterId,
    ) : BookDetailsCommand({ toggleSelected(chapter) })

    /** Every chapter loaded is picked. */
    data object SelectAll : BookDetailsCommand({ selectAll() })

    /** Leaves the selection. */
    data object LeaveSelection : BookDetailsCommand({ clearSelection() })

    /** [action] for the chapters picked. */
    class OnSelection(
        val action: BookDetailsAction,
    ) : BookDetailsCommand({ actOnSelection(action) })

    /** [action] for the whole book. */
    class OnBook(
        val action: BookDetailsAction,
    ) : BookDetailsCommand({ actOnBook(action) })

    /** Whether the book downloads its new chapters by itself. */
    class Automatic(
        val setting: AutomaticDownload,
    ) : BookDetailsCommand({ setAutomaticDownload(setting) })

    /** Tells [told] whose selection this is, to save beside it. */
    class ReadSelectionOwner(
        val told: (UserId?) -> Unit,
    ) : BookDetailsCommand({ told(selectionOwner()) })

    /** The chapters saved before the process ended; the object takes them only from their [owner]. */
    class RestoreSelection(
        val owner: UserId?,
        val chapters: List<ChapterId>,
    ) : BookDetailsCommand({ restoreSelection(owner, chapters) })

    /** The notice was shown. */
    data object NoticeTold : BookDetailsCommand({ dismissNotice() })
}

/** Whether the object that told this has no more to tell, because the user is another one. */
internal fun BookDetailsState.endedWithItsSession(): Boolean {
    val failure = (this as? BookDetailsState.Failed)?.failure as? BookDetailsFailure.Shared
    return failure?.code is ErrorCode.SessionEnded
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun BookDetailsScreen.states(): Flow<BookDetailsState> =
    watchFlow { sink -> subscribeState(BookDetailsStateRelay(sink)) }

private class BookDetailsStateRelay(
    private val sink: WatchSink<BookDetailsState>,
) : BookDetailsStateListener {
    override fun value(state: BookDetailsState) = sink.value(state)

    override fun closed() = sink.closed()
}
