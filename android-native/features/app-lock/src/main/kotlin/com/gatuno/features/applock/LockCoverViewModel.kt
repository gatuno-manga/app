package com.gatuno.features.applock

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LockStatus
import com.gatuno.core.stream.lockStatus
import com.gatuno.featureapi.route.AppLockRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/**
 * The ViewModel of the lock cover, over the lock state and the two commands of the app crate (#429).
 * The cover is no destination, so its owner is the Activity: a rotation keeps it, and it outlives the
 * unlock. What it holds belongs to one lock: it starts again when the app opens, and an answer that
 * comes later is dropped.
 *
 * It asks for the unlock by itself once per lock, when the cover first shows on a resumed Activity.
 * The lock state asks for the prompt itself at that moment, so the request shares that prompt and
 * learns how it ended. After a prompt the user closed, only a tap asks again.
 */
internal class LockCoverViewModel(
    core: Core,
    inputs: ScreenInputs<AppLockRoute>,
) : ScreenViewModel<AppLockRoute>(core, inputs) {
    private val commands = LockCoverCommands(core.app())
    private val shown = MutableStateFlow(LockCoverState())

    val state: StateFlow<LockCoverState> = shown.asStateFlow()

    /** Counts the locks: the answer to a command of an earlier one says nothing about this one. */
    private var lock = 0
    private var resumed = false

    /** Whether the cover asks with no tap: it has not asked yet, or a prompt may be able to run again. */
    private var owesRequest = true

    init {
        // Neither holds the app's own restart back: this one lasts as long as the cover.
        unheld { core.app().lockStatus().collect(::follow) }
    }

    /** Runs while the cover is shown on a resumed Activity, so while a prompt can open. */
    suspend fun whileResumed() {
        resumed = true
        // The user can have come from the settings with a screen lock: the prompt may run again.
        if (shown.value.reset != ResetOffer.None) owesRequest = true
        askWhenOwed()
        try {
            awaitCancellation()
        } finally {
            resumed = false
        }
    }

    fun unlock() {
        if (shown.value.running == null) run(CoverCommand.Unlock, commands::unlock)
    }

    fun askReset() = shown.update { if (it.canReset()) it.copy(reset = ResetOffer.Confirming) else it }

    fun cancelReset() = shown.update { it.copy(reset = it.reset.withoutQuestion()) }

    fun confirmReset() {
        if (shown.value.canReset()) run(CoverCommand.Reset, commands::reset)
    }

    override fun refused(error: ErrorCode) = shown.update { it.after(CommandEnd.Failed(CoverMessage.Shared(error))) }

    private fun run(
        which: CoverCommand,
        send: suspend () -> CommandEnd,
    ) {
        if (which == CoverCommand.Unlock) owesRequest = false
        shown.update { it.whileRunning(which) }
        val asked = lock
        // An unlock waits for the user: it is no work to be cut off.
        val answered: suspend () -> Unit = answer@{
            val end = send()
            if (asked != lock) return@answer
            if (end == CommandEnd.Open) return@answer startAgain()
            // No prompt was shown: the next resume asks for it.
            if (which == CoverCommand.Unlock && end == CommandEnd.Silent) owesRequest = true
            shown.update { it.after(end).copy(proof = commands.proof()) }
        }
        if (which == CoverCommand.Unlock) unheld(answered) else command(answered)
    }

    private fun follow(status: LockStatus) {
        if (status == LockStatus.UNLOCKED) return startAgain()
        val before = shown.value
        val cannotPrompt = status == LockStatus.LOCKED_CANNOT_PROMPT
        val reset = if (cannotPrompt) maxOf(before.reset, ResetOffer.Offered) else ResetOffer.None
        shown.value = before.copy(proof = commands.proof(), reset = reset)
        // The prompt of the lock state found it, not a request of the cover: then the cover asks why.
        if (cannotPrompt && before.running == null && before.message !is CoverMessage.CannotPrompt) {
            owesRequest = true
            askWhenOwed()
        }
    }

    private fun askWhenOwed() {
        if (resumed && owesRequest) unlock()
    }

    private fun startAgain() {
        lock++
        owesRequest = true
        shown.value = LockCoverState(proof = commands.proof())
    }
}
