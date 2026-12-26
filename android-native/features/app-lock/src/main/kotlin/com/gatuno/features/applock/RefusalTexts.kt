package com.gatuno.features.applock

import androidx.annotation.StringRes
import com.gatuno.core.ffi.AppLockChangeException

/**
 * What the page says of the change, or `null` when there is nothing to say: a dismissed prompt leaves
 * the switch where it was (`LOCK-C1`), and a change asked for while a prompt shows is ignored
 * (`LOCK-C15`). A missing biometric reads as what to do about it for the control that was tapped.
 */
@get:StringRes
@Suppress("CyclomaticComplexMethod") // one case per error: the table is the point
internal val RefusedChange.message: Int?
    get() =
        when (reason) {
            is AppLockChangeException.Ignored, is AppLockChangeException.Dismissed -> null
            is AppLockChangeException.LockedOut -> R.string.app_lock_app_lock_error_locked_out
            is AppLockChangeException.NoScreenLock -> R.string.app_lock_app_lock_error_no_credentials
            is AppLockChangeException.NoBiometricsEnrolled ->
                orFallback(R.string.app_lock_app_lock_fallback_needs_biometric)
            is AppLockChangeException.NoSensor -> orFallback(R.string.app_lock_app_lock_fallback_no_sensor)
            is AppLockChangeException.Unavailable -> R.string.app_lock_app_lock_error_unavailable
            is AppLockChangeException.NotProved -> R.string.app_lock_app_lock_error_failed
            is AppLockChangeException.NotSaved, is AppLockChangeException.Shared ->
                R.string.app_lock_app_lock_error_save
        }

/** The way out of a missing biometric is the fallback switch: under the lock, over the grace period. */
@StringRes
private fun RefusedChange.orFallback(
    @StringRes ofFallback: Int,
): Int =
    when (setting) {
        LockSetting.Lock -> R.string.app_lock_app_lock_enable_needs_biometric
        LockSetting.Fallback -> ofFallback
        LockSetting.Grace -> R.string.app_lock_page_grace_needs_biometric
    }
