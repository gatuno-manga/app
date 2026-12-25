package com.gatuno.features.browse

import androidx.lifecycle.viewModelScope
import com.gatuno.core.ffi.BrowseScreen
import com.gatuno.core.ffi.BrowseState
import com.gatuno.core.ffi.BrowseStateListener
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.profileSummary
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.BrowseRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.stateIn

/**
 * The ViewModel of the books list. The object of #445, #577 and #578 owns the query, the pages, the
 * filter draft and the reloads; this only bridges it and closes it with the back-stack entry.
 *
 * The inputs follow the search text and the sort, and lose the focus once it was given, so a
 * screen built again after process death asks for the same books and does not take the focus again.
 */
class BrowseViewModel(
    core: Core,
    inputs: ScreenInputs<BrowseRoute>,
) : ScreenViewModel<BrowseRoute>(core, inputs) {
    /** The text the search field opens with; the field owns it from then on. */
    val openingSearch: String = route.search.orEmpty()

    private val books =
        handle(create = { core.browse().openAt(it) }, current = { it.state() }, updates = { it.states() })

    /** The books, the filter sheet and what the list says of itself. */
    val state: StateFlow<BrowseState> = books.state

    /** What the profile action shows (#415); null until the first summary arrives. */
    val profile: StateFlow<ProfileSummary?> =
        core
            .account()
            .profileSummary()
            .catch { refusal -> if (refusal !is ErrorCode) throw refusal }
            .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    internal fun send(command: BooksCommand) {
        when (command) {
            is BooksCommand.Search -> replaceInputs(route.copy(search = command.text.ifEmpty { null }))
            is BooksCommand.SortBy -> replaceInputs(route.copy(sort = command.sort.toRoute()))
            is BooksCommand.FocusTaken -> replaceInputs(route.copy(focus = null))
            else -> Unit
        }
        books.command(command.run)
    }
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun BrowseScreen.states(): Flow<BrowseState> = watchFlow { sink -> subscribeState(BrowseStateRelay(sink)) }

private class BrowseStateRelay(
    private val sink: WatchSink<BrowseState>,
) : BrowseStateListener {
    override fun value(state: BrowseState) = sink.value(state)

    override fun closed() = sink.closed()
}
