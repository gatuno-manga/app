package com.gatuno.features.settings

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.SettingsHubState
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.reading.setting
import com.gatuno.designsystem.setting.SettingWrites
import com.gatuno.featureapi.route.ReadingRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.StateFlow

/** The ViewModel of the reading page (`SET-C4`), over a hub object of its own. */
internal class ReadingViewModel(
    core: Core,
    inputs: ScreenInputs<ReadingRoute>,
) : ScreenViewModel<ReadingRoute>(core, inputs) {
    private val screen =
        handle(
            create = { core.settings().openHub() },
            current = { it.state() },
            updates = { it.states() },
        )

    val state: StateFlow<SettingsHubState> = screen.state
    val writes = SettingWrites()

    /** Stores [change]. Taps are stored in their order, so each tap on a step button is one step. */
    fun change(change: ReadingChange) = screen.command { hub -> writes.run(change.setting) { hub.store(change) } }
}
