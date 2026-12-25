package com.gatuno.features.browse

import com.gatuno.core.ffi.BrowseFilterLists
import com.gatuno.core.ffi.BrowseScreen
import com.gatuno.core.ffi.BrowseState
import com.gatuno.core.ffi.BrowseStateListener
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.withContext

/**
 * The state of the object, as a flow. See [watchFlow] for what it guarantees.
 *
 * The stream leaves the lists of tags and authors out, because a server can have thousands of them
 * and every edit of the draft is a state. They are asked for once per revision, off the main
 * thread, and put back in each state of that revision. A state whose lists changed again in the
 * meantime is left out: the one with the new revision follows it.
 */
internal fun BrowseScreen.states(): Flow<BrowseState> =
    flow {
        var held: BrowseFilterLists? = null
        lightStates().collect { state ->
            val revision = state.filterSheet?.optionsRevision
            if (revision == null) {
                held = null
                emit(state)
            } else {
                if (held?.optionsRevision != revision) held = lists()
                held?.takeIf { it.optionsRevision == revision }?.let { emit(state.with(it)) }
            }
        }
    }

private fun BrowseScreen.lightStates(): Flow<BrowseState> =
    watchFlow { sink -> subscribeStateWithoutOptions(BrowseStateRelay(sink)) }

private suspend fun BrowseScreen.lists(): BrowseFilterLists? =
    withContext(Dispatchers.Default) {
        try {
            filterOptions()
        } catch (gone: IllegalStateException) {
            // The ViewModel was cleared and closed the object first; else it is a bug.
            currentCoroutineContext().ensureActive()
            throw gone
        }
    }

private fun BrowseState.with(lists: BrowseFilterLists): BrowseState =
    copy(filterSheet = filterSheet?.copy(tags = lists.tags, authors = lists.authors))

private class BrowseStateRelay(
    private val sink: WatchSink<BrowseState>,
) : BrowseStateListener {
    override fun value(state: BrowseState) = sink.value(state)

    override fun closed() = sink.closed()
}
