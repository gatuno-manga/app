package com.gatuno.features.settings

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.SensitiveContent
import com.gatuno.core.ffi.SettingsHubScreen
import com.gatuno.core.ffi.SettingsHubState
import com.gatuno.core.ffi.SettingsHubStateListener
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.designsystem.setting.SettingWrites
import com.gatuno.featureapi.route.SettingsHubRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

/**
 * The ViewModel of the settings list. The state is whole at the first read and is the core's alone:
 * the card and the entries follow the session. It names the user, so it is never logged.
 */
internal class SettingsHubViewModel(
    core: Core,
    inputs: ScreenInputs<SettingsHubRoute>,
) : ScreenViewModel<SettingsHubRoute>(core, inputs) {
    private val screen =
        handle(
            create = { core.settings().openHub() },
            current = { it.state() },
            updates = { it.states() },
        )

    val state: StateFlow<SettingsHubState> = screen.state
    val writes = SettingWrites()

    /** Stores [choice]; the switch moves when it is stored (`SET-C3`). */
    fun showSensitive(choice: SensitiveContent) =
        screen.command { hub -> writes.run(SensitiveContent::class) { hub.setSensitiveContent(choice) } }
}

/** The state of the hub object, as a flow, for each page over one. See [watchFlow] for what it guarantees. */
internal fun SettingsHubScreen.states(): Flow<SettingsHubState> =
    watchFlow { sink -> subscribeState(SettingsHubStateRelay(sink)) }

private class SettingsHubStateRelay(
    private val sink: WatchSink<SettingsHubState>,
) : SettingsHubStateListener {
    override fun value(state: SettingsHubState) = sink.value(state)

    override fun closed() = sink.closed()
}
