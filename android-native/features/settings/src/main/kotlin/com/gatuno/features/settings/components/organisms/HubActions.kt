package com.gatuno.features.settings.components.organisms

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.SettingsEntry

/** Where each entry opens, `null` for one that is not drawn, and what a tap does with the destination. */
@Immutable
internal class HubActions(
    val opens: (SettingsEntry) -> Destination?,
    val open: (Destination) -> Unit,
)
