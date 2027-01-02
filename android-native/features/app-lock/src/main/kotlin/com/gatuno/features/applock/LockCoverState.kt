package com.gatuno.features.applock

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.ErrorCode

/** What the lock cover shows. */
@Immutable
internal data class LockCoverState(
    val proof: UnlockProof = UnlockProof.DeviceCredential,
    val running: CoverCommand? = null,
    val message: CoverMessage? = null,
    val unlockLabel: UnlockLabel = UnlockLabel.Unlock,
    val reset: ResetOffer = ResetOffer.None,
)

/** What the two actions of the cover call. */
@Immutable
internal data class LockCallbacks(
    val onUnlock: () -> Unit,
    val onReset: () -> Unit,
)

/** What an unlock takes; the description names it. */
internal enum class UnlockProof { DeviceCredential, BiometricOnly }

/** The command the cover waits for. While there is one, neither action takes a tap. */
internal enum class CoverCommand { Unlock, Reset }

/** What the unlock button reads: "try again" once an attempt on this cover failed. */
internal enum class UnlockLabel { Unlock, TryAgain }

/** The way out of a lock whose prompt cannot run: not there, its action, or its question. */
internal enum class ResetOffer { None, Offered, Confirming }

/** The one line under the description: how the last command failed. */
internal sealed interface CoverMessage {
    /** The user closed the prompt: no error, so its colour is neutral. */
    data object Cancelled : CoverMessage

    data object LockedOut : CoverMessage

    data object Failed : CoverMessage

    /** The prompt passed and the app could not be opened. */
    data object NotOpened : CoverMessage

    /** Why no prompt can run now. */
    enum class CannotPrompt : CoverMessage { NoScreenLock, NoBiometrics, NoSensor, Unavailable }

    /** The reset could not end the session: nothing was written. */
    data object SessionMayRemain : CoverMessage

    /** The reset ended the session and could not turn the lock off. */
    data object LockStaysOn : CoverMessage

    data class Shared(
        val code: ErrorCode,
    ) : CoverMessage
}

/** The state while [command] runs. A new unlock clears the last failure; a reset leaves it (#428). */
internal fun LockCoverState.whileRunning(command: CoverCommand): LockCoverState =
    copy(
        running = command,
        message = message.takeIf { command == CoverCommand.Reset },
        reset = reset.withoutQuestion(),
    )

/** The state after a command that left the app locked. */
internal fun LockCoverState.after(end: CommandEnd): LockCoverState {
    val failure = (end as? CommandEnd.Failed)?.message ?: return copy(running = null)
    val label = if (running == CoverCommand.Unlock) UnlockLabel.TryAgain else unlockLabel
    return copy(running = null, message = failure, unlockLabel = label)
}

/** Whether a tap on the reset, or on its confirmation, does something. */
internal fun LockCoverState.canReset(): Boolean = running == null && reset != ResetOffer.None

internal fun ResetOffer.withoutQuestion(): ResetOffer = if (this == ResetOffer.Confirming) ResetOffer.Offered else this
