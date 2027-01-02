package com.gatuno.features.applock.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.AppLockPageState
import com.gatuno.core.ffi.DeviceScreenLock
import com.gatuno.core.ffi.LockChoices
import com.gatuno.core.ffi.LockMode
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.applock.R
import com.gatuno.features.applock.components.molecules.FallbackSwitch
import com.gatuno.features.applock.components.molecules.GraceChoice
import com.gatuno.features.applock.components.molecules.LockNotice
import com.gatuno.features.applock.components.molecules.LockSwitch

/**
 * Whether the page says that a choice went back to its default (#980): only while the choices it
 * speaks of are on it, which takes a lock that is on and a screen lock.
 */
internal val AppLockPageState.tellsChoices: Boolean
    get() =
        choices == LockChoices.REPLACED &&
            lock == LockMode.ENABLED &&
            screenLock == DeviceScreenLock.PRESENT

/**
 * The controls of the lock, under the notice of the choices that went back to their defaults when
 * there is one. A device that cannot authenticate has the notice in their place, and the
 * switch only when the lock is on, so it can be turned off (`LOCK-C11`).
 */
@Composable
internal fun AppLockForm(
    state: AppLockPageState,
    actions: AppLockActions,
    modifier: Modifier = Modifier,
) {
    val on = state.lock == LockMode.ENABLED
    val usable = state.screenLock == DeviceScreenLock.PRESENT
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l)) {
        if (state.tellsChoices) {
            LockNotice(stringResource(R.string.app_lock_page_choices_replaced))
        }
        if (!usable) LockNotice(stringResource(noticeOf(state.lock)))
        if (usable || on) {
            Column {
                LockSwitch(state.lock, state.credential, actions.onTurn)
                if (usable) FallbackSwitch(state.credential, actions.onAllow)
            }
        }
        if (usable && on) GraceChoice(state.grace, actions.onChoose)
    }
}

private fun noticeOf(lock: LockMode): Int =
    when (lock) {
        LockMode.DISABLED -> R.string.app_lock_app_lock_unsupported_desc
        LockMode.ENABLED -> R.string.app_lock_app_lock_unsupported_enabled_desc
    }
