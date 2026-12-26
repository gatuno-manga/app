package com.gatuno.app.shell

import android.view.Window
import androidx.annotation.MainThread
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LockEnabled
import com.gatuno.core.ffi.LockStatus
import com.gatuno.featureapi.window.SecureHold
import com.gatuno.featureapi.window.SecureWindows
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.combine

/**
 * The hold of the app lock on [window] (`LOCK-C8`, `LOCK-G1`): while the lock is on, what the window
 * shows stays out of screenshots, recordings and the thumbnail of the recent apps.
 *
 * It holds from the moment it is made, in `onCreate`, because the core says whether the lock is on
 * only later: a first frame, and the window of a recreated Activity, would else be open for a while.
 * It lets go when the core says that the lock is off and the app open, and at no other time: a core that says nothing
 * more leaves the window as it is.
 */
@MainThread
internal class LockedWindow(
    private val window: Window,
) {
    private var hold: SecureHold? = SecureWindows.hold(window)

    /** Follows the switch of the lock and whether the app is open until the caller is cancelled. */
    suspend fun follow(
        enabled: Flow<LockEnabled>,
        status: Flow<LockStatus>,
    ) = combine(enabled, status) { switch, now -> switch == LockEnabled.DISABLED && now == LockStatus.UNLOCKED }
        .catch { refusal -> if (refusal !is ErrorCode) throw refusal }
        .collect { free -> if (free) release() else hold = hold ?: SecureWindows.hold(window) }

    private fun release() {
        hold?.release()
        hold = null
    }
}
