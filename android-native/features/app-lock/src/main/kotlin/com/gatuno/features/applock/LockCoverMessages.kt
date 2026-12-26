package com.gatuno.features.applock

import androidx.annotation.StringRes
import com.gatuno.core.ffi.ResetException
import com.gatuno.core.ffi.UnlockException
import com.gatuno.designsystem.error.messageRes

/**
 * What the cover says of an unlock request that failed; `null` when there is nothing to say: no
 * Activity was there to show the prompt, or another prompt is open and answers.
 */
internal fun UnlockException.toCoverMessage(): CoverMessage? =
    when (this) {
        is UnlockException.Cancelled -> CoverMessage.Cancelled
        is UnlockException.LockedOut -> CoverMessage.LockedOut
        is UnlockException.Failed -> CoverMessage.Failed
        is UnlockException.NoScreenLock -> CoverMessage.CannotPrompt.NoScreenLock
        is UnlockException.NoBiometricsEnrolled -> CoverMessage.CannotPrompt.NoBiometrics
        is UnlockException.NoSensor -> CoverMessage.CannotPrompt.NoSensor
        is UnlockException.Unavailable -> CoverMessage.CannotPrompt.Unavailable
        is UnlockException.ValuesNotRewritten -> CoverMessage.NotOpened
        is UnlockException.Shared -> CoverMessage.Shared(code)
        is UnlockException.NoUi, is UnlockException.Busy -> null
    }

/** What the cover says of a reset that failed; `null` when a prompt can run again, so none was due. */
internal fun ResetException.toCoverMessage(): CoverMessage? =
    when (this) {
        is ResetException.SessionMayRemain -> CoverMessage.SessionMayRemain
        is ResetException.ValuesNotWritten -> CoverMessage.LockStaysOn
        is ResetException.Shared -> CoverMessage.Shared(code)
        is ResetException.NotCannotPrompt -> null
    }

/** The string of a message. The `when` is exhaustive: a new case does not compile without one. */
@StringRes
internal fun CoverMessage.messageRes(): Int =
    when (this) {
        CoverMessage.Cancelled -> R.string.app_lock_app_lock_error_cancelled
        CoverMessage.LockedOut -> R.string.app_lock_app_lock_error_locked_out
        CoverMessage.Failed -> R.string.app_lock_app_lock_error_failed
        CoverMessage.NotOpened -> R.string.app_lock_cover_error_not_opened
        CoverMessage.CannotPrompt.NoScreenLock -> R.string.app_lock_app_lock_error_no_credentials
        CoverMessage.CannotPrompt.NoBiometrics -> R.string.app_lock_app_lock_error_no_biometrics
        CoverMessage.CannotPrompt.NoSensor -> R.string.app_lock_app_lock_error_no_biometric_hardware
        CoverMessage.CannotPrompt.Unavailable -> R.string.app_lock_app_lock_error_unavailable
        CoverMessage.SessionMayRemain -> R.string.app_lock_cover_error_session_may_remain
        CoverMessage.LockStaysOn -> R.string.app_lock_cover_error_lock_stays_on
        is CoverMessage.Shared -> code.messageRes()
    }
