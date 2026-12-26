package com.gatuno.features.applock.components.organisms

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.AppLockGrace
import com.gatuno.core.ffi.DeviceCredential
import com.gatuno.core.ffi.LockMode

/** What the controls of the page ask for. */
@Immutable
internal class AppLockActions(
    val onTurn: (LockMode) -> Unit,
    val onAllow: (DeviceCredential) -> Unit,
    val onChoose: (AppLockGrace) -> Unit,
)
