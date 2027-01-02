package com.gatuno.features.applock.components.molecules

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.DeviceCredential
import com.gatuno.core.ffi.LockMode
import com.gatuno.designsystem.components.molecules.AppSwitchRow
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.features.applock.R

/** The switch of the lock (`LOCK-C1`). It says what unlocks the app with [credential]. */
@Composable
internal fun LockSwitch(
    lock: LockMode,
    credential: DeviceCredential,
    onTurn: (LockMode) -> Unit,
    modifier: Modifier = Modifier,
) {
    val description =
        when (credential) {
            DeviceCredential.ALLOWED -> R.string.app_lock_app_lock_switch_desc
            DeviceCredential.DENIED -> R.string.app_lock_app_lock_switch_desc_biometric_only
        }
    AppSwitchRow(
        text = ListItemText(stringResource(R.string.app_lock_app_lock_switch_title), stringResource(description)),
        checked = lock == LockMode.ENABLED,
        onChange = { on -> onTurn(if (on) LockMode.ENABLED else LockMode.DISABLED) },
        modifier = modifier,
        tile = {},
    )
}

/** The switch that lets the screen lock stand in for a biometric (`LOCK-C5`). */
@Composable
internal fun FallbackSwitch(
    credential: DeviceCredential,
    onAllow: (DeviceCredential) -> Unit,
    modifier: Modifier = Modifier,
) {
    val description =
        when (credential) {
            DeviceCredential.ALLOWED -> R.string.app_lock_app_lock_fallback_on_desc
            DeviceCredential.DENIED -> R.string.app_lock_app_lock_fallback_off_desc
        }
    AppSwitchRow(
        text = ListItemText(stringResource(R.string.app_lock_app_lock_fallback_title), stringResource(description)),
        checked = credential == DeviceCredential.ALLOWED,
        onChange = { on -> onAllow(if (on) DeviceCredential.ALLOWED else DeviceCredential.DENIED) },
        modifier = modifier,
        tile = {},
    )
}
