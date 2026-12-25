package com.gatuno.features.settings

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.DownloadNetwork
import com.gatuno.core.ffi.DownloadRuleType
import com.gatuno.core.ffi.DownloadRulesScreen
import com.gatuno.core.ffi.DownloadRulesState
import com.gatuno.core.ffi.DownloadRulesStateListener
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.DownloadRulesRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

/**
 * The ViewModel of the download rules page (`SET-C8`). The object of the core shows a choice at once,
 * stores it and takes it back when that fails; this keeps only which failure was already told.
 */
internal class DownloadRulesViewModel(
    core: Core,
    inputs: ScreenInputs<DownloadRulesRoute>,
) : ScreenViewModel<DownloadRulesRoute>(core, inputs) {
    private val screen =
        handle(
            create = { core.settings().openDownloadRules() },
            current = { it.state() },
            updates = { it.states() },
        )

    val state: StateFlow<DownloadRulesState> = screen.state

    /** The failed saves the user was told of, as a count of [DownloadRulesState.failedSaves]. */
    var toldFailures: UInt = 0u
        private set

    fun choose(
        type: DownloadRuleType,
        network: DownloadNetwork,
    ) = screen.command { it.choose(type, network) }

    /** The message of the first [failures] was shown to its end. */
    fun told(failures: UInt) {
        toldFailures = failures
    }
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun DownloadRulesScreen.states(): Flow<DownloadRulesState> =
    watchFlow { sink -> subscribeState(DownloadRulesStateRelay(sink)) }

private class DownloadRulesStateRelay(
    private val sink: WatchSink<DownloadRulesState>,
) : DownloadRulesStateListener {
    override fun value(state: DownloadRulesState) = sink.value(state)

    override fun closed() = sink.closed()
}
