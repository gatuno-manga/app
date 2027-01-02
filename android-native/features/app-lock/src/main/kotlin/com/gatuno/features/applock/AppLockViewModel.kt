package com.gatuno.features.applock

import com.gatuno.core.ffi.AppLockChangeException
import com.gatuno.core.ffi.AppLockGrace
import com.gatuno.core.ffi.AppLockPage
import com.gatuno.core.ffi.AppLockPageState
import com.gatuno.core.ffi.AppLockPageStateListener
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.DeviceCredential
import com.gatuno.core.ffi.LockMode
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.AppLockRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update

/** The control a change was asked for with. */
internal enum class LockSetting { Lock, Fallback, Grace }

/** A change that was not made: its [setting], why, and which change of the page it was. */
internal data class RefusedChange(
    val setting: LockSetting,
    val reason: AppLockChangeException,
    val number: Int,
)

/**
 * The ViewModel of the app lock page. The object of the core holds the values and the rules, and its
 * state changes only when a value is stored; this keeps only the refusal the page has to tell.
 */
internal class AppLockViewModel(
    core: Core,
    inputs: ScreenInputs<AppLockRoute>,
) : ScreenViewModel<AppLockRoute>(core, inputs) {
    private val page =
        handle(
            create = { core.appLock().openPage() },
            current = { it.state() },
            updates = { it.states() },
        )
    private val untold = MutableStateFlow<RefusedChange?>(null)
    private val turningOn = MutableStateFlow(0)
    private var changes = 0
    private var lastGrace = 0

    val state: StateFlow<AppLockPageState> = page.state
    val refusal: StateFlow<RefusedChange?> = untold.asStateFlow()

    /**
     * Whether the window is to be secure for the lock (`LOCK-C8`): while it is on, and from the tap that
     * turns it on. The shell secures the window once the core says that the lock is on, a moment after
     * the prompt passed.
     */
    val secure: Flow<Boolean> =
        combine(state, turningOn) { now, turning -> now.lock == LockMode.ENABLED || turning > 0 }

    /** Asks for the lock to be [mode] (`LOCK-C1`). The core proves the user first. */
    fun turnLock(mode: LockMode) =
        change(LockSetting.Lock) {
            if (mode == LockMode.ENABLED) turnOn(it) else it.setLock(mode)
        }

    /** It is over when the change failed, or when [state] says what was stored. */
    private suspend fun turnOn(page: AppLockPage) {
        turningOn.update { it + 1 }
        try {
            page.setLock(LockMode.ENABLED)
            state.first { it == page.state() }
        } finally {
            turningOn.update { it - 1 }
        }
    }

    /** Asks for the screen lock to be accepted or not (`LOCK-C5`). */
    fun allow(credential: DeviceCredential) = change(LockSetting.Fallback) { it.setDeviceCredential(credential) }

    /**
     * Asks for the grace period (`LOCK-C3`). The core proves the user before a longer one. The one shown
     * is sent too: an earlier tap can be on its way.
     */
    fun choose(grace: AppLockGrace) = change(LockSetting.Grace) { it.setGrace(grace) }

    /** The page showed that a choice went back to its default (#980): no later page says it again. */
    fun noticeShown() = page.command { it.toldChoices() }

    /** The page is not shown any more: a prompt it asked for changes nothing then. */
    fun leave() = page.command { it.leave() }

    /** The person was told of [refusal]. */
    fun told(refusal: RefusedChange) {
        untold.compareAndSet(refusal, null)
    }

    /** A new try takes back the message of the one before. */
    private fun change(
        setting: LockSetting,
        ask: suspend (AppLockPage) -> Unit,
    ) = page.command {
        val number = ++changes
        val graceBefore = lastGrace
        if (setting == LockSetting.Grace) lastGrace = number
        untold.value = null
        try {
            ask(it)
        } catch (_: AppLockChangeException.Ignored) {
            // It replaces nothing: the choice before it still has its prompt.
            if (lastGrace == number) lastGrace = graceBefore
        } catch (reason: AppLockChangeException) {
            refuse(RefusedChange(setting, reason, number))
        }
    }

    /** A grace period chosen after the one that failed is still to come, so only the last one is told. */
    private fun refuse(refused: RefusedChange) {
        val replaced = refused.setting == LockSetting.Grace && refused.number != lastGrace
        if (!replaced && refused.message != null) untold.value = refused
    }
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun AppLockPage.states(): Flow<AppLockPageState> =
    watchFlow { sink -> subscribeState(AppLockPageStateRelay(sink)) }

private class AppLockPageStateRelay(
    private val sink: WatchSink<AppLockPageState>,
) : AppLockPageStateListener {
    override fun value(state: AppLockPageState) = sink.value(state)

    override fun closed() = sink.closed()
}
