package com.gatuno.features.home

import androidx.lifecycle.viewModelScope
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.HomeScreen
import com.gatuno.core.ffi.HomeState
import com.gatuno.core.ffi.HomeStateListener
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.globalState
import com.gatuno.core.stream.profileSummary
import com.gatuno.core.stream.watchFlow
import com.gatuno.designsystem.book.BookActions
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn

/**
 * The ViewModel of the home. The object of #441 owns the state, the loads and the reloads; this
 * only bridges it and closes it with the back-stack entry (`HOME-G1`). The home object carries no
 * profile and no connection, so both are watched beside it, in the same scope.
 */
class HomeViewModel(
    core: Core,
    inputs: ScreenInputs<HomeRoute>,
) : ScreenViewModel<HomeRoute>(core, inputs) {
    private val home =
        handle(create = { core.home().open() }, current = { it.state() }, updates = { it.states() })

    /** The sections and what the page as a whole says. */
    val state: StateFlow<HomeState> = home.state

    /** What the profile action shows (#415); null until the first summary arrives. */
    val profile: StateFlow<ProfileSummary?> = core.account().profileSummary().held()

    /** Whether the server answers (#571); null until the first value arrives. */
    val connection: StateFlow<Connection?> =
        core
            .app()
            .globalState()
            .map { it.connection }
            .held()

    /** The quick actions of the book cards (#611). */
    val bookActions: BookActions = BookActions(core, viewModelScope)

    /** Asks for what failed again; the object decides what that is. */
    fun retry() = home.command { it.retry() }

    /** Holds the last value for the life of the ViewModel, also after the core refused the stream. */
    private fun <T : Any> Flow<T>.held(): StateFlow<T?> =
        catch { refusal -> if (refusal !is ErrorCode) throw refusal }
            .stateIn(viewModelScope, SharingStarted.Eagerly, null)
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun HomeScreen.states(): Flow<HomeState> = watchFlow { sink -> subscribeState(HomeStateRelay(sink)) }

private class HomeStateRelay(
    private val sink: WatchSink<HomeState>,
) : HomeStateListener {
    override fun value(state: HomeState) = sink.value(state)

    override fun closed() = sink.closed()
}
