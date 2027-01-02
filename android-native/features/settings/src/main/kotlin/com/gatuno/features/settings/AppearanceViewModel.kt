package com.gatuno.features.settings

import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.SettingsHubState
import com.gatuno.designsystem.setting.SettingWrites
import com.gatuno.featureapi.route.AppearanceRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.StateFlow

/** The ViewModel of the appearance page (`SET-C1`), over a hub object of its own. */
internal class AppearanceViewModel(
    core: Core,
    inputs: ScreenInputs<AppearanceRoute>,
) : ScreenViewModel<AppearanceRoute>(core, inputs) {
    private val screen =
        handle(
            create = { core.settings().openHub() },
            current = { it.state() },
            updates = { it.states() },
        )

    val state: StateFlow<SettingsHubState> = screen.state
    val writes = SettingWrites()

    /**
     * Stores [theme]. The theme already shown is sent too: an earlier tap can still be on its way, and
     * the last one is the one that stays.
     */
    fun choose(theme: AppTheme) = screen.command { hub -> writes.run(AppTheme::class) { hub.setTheme(theme) } }
}
