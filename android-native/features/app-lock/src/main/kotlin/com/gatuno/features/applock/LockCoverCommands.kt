package com.gatuno.features.applock

import com.gatuno.core.ffi.App
import com.gatuno.core.ffi.ResetException
import com.gatuno.core.ffi.UnlockAccepts
import com.gatuno.core.ffi.UnlockException

/** How a command of the cover ended. */
internal sealed interface CommandEnd {
    /** The app is open. */
    data object Open : CommandEnd

    /** Still locked, and there is nothing to say of it. */
    data object Silent : CommandEnd

    /** Still locked, and why. */
    data class Failed(
        val message: CoverMessage,
    ) : CommandEnd
}

/** The commands of the app crate as the cover needs them: each failure is what the cover says of it. */
internal class LockCoverCommands(
    private val app: App,
) {
    suspend fun unlock(): CommandEnd =
        try {
            app.unlock()
            CommandEnd.Open
        } catch (failure: UnlockException) {
            endOf(failure.toCoverMessage())
        }

    suspend fun reset(): CommandEnd =
        try {
            app.resetLock()
            CommandEnd.Open
        } catch (failure: ResetException) {
            endOf(failure.toCoverMessage())
        }

    fun proof(): UnlockProof =
        when (app.unlockAccepts()) {
            UnlockAccepts.DEVICE_CREDENTIAL -> UnlockProof.DeviceCredential
            UnlockAccepts.BIOMETRIC_ONLY -> UnlockProof.BiometricOnly
        }

    private fun endOf(message: CoverMessage?): CommandEnd = message?.let(CommandEnd::Failed) ?: CommandEnd.Silent
}
