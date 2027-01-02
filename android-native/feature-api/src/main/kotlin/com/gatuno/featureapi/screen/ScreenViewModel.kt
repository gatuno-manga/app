package com.gatuno.featureapi.screen

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.featureapi.route.Route
import com.gatuno.featureapi.unfinished.Unfinished
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/**
 * The base of every screen's ViewModel (#587), and the only ViewModel supertype a feature may
 * name (detekt: `ViewModelBaseClass`). One ViewModel per screen, owned by the screen's
 * back-stack entry: get it with [screenViewModel].
 *
 * The Rust core owns the state of a screen in one object per screen. A subclass asks for it with
 * [handle], which creates the object from the inputs, shows its state as a `StateFlow` and
 * closes it when the entry leaves the back stack. A screen with two independent parts calls
 * [handle] twice; a screen of a feature with no Rust object calls it never and uses [command]
 * for the commands it sends to [core].
 *
 * It keeps presentation state only. Nothing of Rust is saved: after process death the ViewModel
 * is built again from the saved inputs and creates a new object. A configuration change keeps
 * the ViewModel and its objects.
 *
 * Everything here runs on the main thread, as a ViewModel does. That sets one rule for a screen
 * object: its constructor ([handle]'s `create`) and its first state read (`current`) touch only
 * memory, because the ViewModel is built while the screen is composed. Anything that needs I/O
 * (the database, the network, the disk) is not part of the first state: the feature's own state
 * has a loading variant, the object starts with it and tells the loaded one through [handle]'s
 * state stream, from Rust's own threads.
 */
abstract class ScreenViewModel<R : Route>(
    /** The Rust core. A test passes the `FakeCore` of `:testing`. */
    protected val core: Core,
    private val inputs: ScreenInputs<R>,
) : ViewModel() {
    private val screens = mutableListOf<AutoCloseable>()
    private var cleared = false

    /** The inputs of the screen: the route of its destination, or what [replaceInputs] saved. */
    protected val route: R get() = inputs.current

    /**
     * Saves [route] as the inputs, so a rebuild after process death opens where the user was.
     * It creates no object: the one that is open goes on.
     */
    protected fun replaceInputs(route: R) = inputs.replace(route)

    /**
     * Creates a screen object and holds it until the ViewModel is cleared.
     *
     * [create] is the only place the object comes from: a call of a [core] accessor or of a
     * method of another object, with what it needs from the inputs. It constructs nothing
     * (detekt: `NoGeneratedObjectConstruction`). [current] reads the state the object has now,
     * so the first composition has a state to draw; [updates] is its state stream, a
     * `watchFlow` over its `subscribe…` call. The stream is followed until the ViewModel is
     * cleared, shown or not, so the state is always the one of the object.
     *
     * When [create] or [current] fails, every object this ViewModel created is closed and the
     * failure is thrown: the screen has no state to show. A stream the core refuses (its gate
     * is closed for good, and the shell shows its blocking screen) leaves the state as it is.
     */
    protected fun <O : AutoCloseable, S> handle(
        create: (R) -> O,
        current: (O) -> S,
        updates: (O) -> Flow<S>,
    ): ScreenHandle<O, S> {
        check(!cleared) { "A screen object is created with its ViewModel, not after it was cleared." }
        val opened =
            runCatching {
                // Held first, so a failure of `current` closes it too.
                val screen = create(route).also { screens += it }
                screen to current(screen)
            }.onFailure { failure -> abandon()?.let(failure::addSuppressed) }
        val (screen, first) = opened.getOrThrow()
        val state =
            updates(screen)
                .catch { refusal -> if (refusal !is ErrorCode) throw refusal }
                .stateIn(viewModelScope, SharingStarted.Eagerly, first)
        return Bound(screen, state)
    }

    /**
     * Sends a command of the screen: [block] runs now, on the main thread, and may suspend on
     * an async command. After the ViewModel was cleared it does not run and nothing is thrown.
     *
     * A command the core refuses throws its [ErrorCode]; it is caught here and handed to
     * [refused], because an exception that leaves a coroutine of the ViewModel scope ends the
     * process. Any other failure is a bug and is not caught. An error enum of one feature
     * crate is not an [ErrorCode]: the command catches it in [block].
     *
     * While it runs the app does not end its own process ([Unfinished]).
     */
    protected fun command(block: suspend () -> Unit) = send { Unfinished.hold(block) }

    /**
     * [command] for a block that lasts as long as the screen or waits for the user, and sends
     * nothing that could be lost: it does not hold a restart of the app back.
     */
    protected fun unheld(block: suspend () -> Unit) = send(block)

    private fun send(block: suspend () -> Unit) {
        if (cleared) return
        viewModelScope.launch {
            try {
                block()
            } catch (refusal: ErrorCode) {
                refused(refusal)
            }
        }
    }

    /**
     * Called, on the main thread, with the code of a command the core refused. A subclass
     * shows it as presentation state; Kotlin maps the code to a string resource and never
     * shows the code itself. The default drops it: the screen then shows no change.
     */
    protected open fun refused(error: ErrorCode) = Unit

    /**
     * Closes every object [handle] created. The scope of the ViewModel is cancelled before this
     * runs, which cancels the subscription of each state stream. A subclass has nothing else
     * to release.
     */
    final override fun onCleared() {
        cleared = true
        closeScreens()?.let { throw it }
    }

    /**
     * Ends a ViewModel whose constructor fails: nothing will clear it, so it cancels the state
     * streams it follows and closes its objects itself.
     */
    private fun abandon(): Throwable? {
        cleared = true
        viewModelScope.cancel()
        return closeScreens()
    }

    /** Closes every object once, the last created first, and answers the first failure. */
    private fun closeScreens(): Throwable? {
        val failures = screens.asReversed().mapNotNull { runCatching { it.close() }.exceptionOrNull() }
        screens.clear()
        return failures.firstOrNull()
    }

    private inner class Bound<O : AutoCloseable, S>(
        private val screen: O,
        override val state: StateFlow<S>,
    ) : ScreenHandle<O, S> {
        override fun command(block: suspend (O) -> Unit) = this@ScreenViewModel.command { block(screen) }

        override fun unheld(block: suspend (O) -> Unit) = this@ScreenViewModel.unheld { block(screen) }
    }
}

/**
 * One screen object of a [ScreenViewModel]: its state, and the way to its commands. The object
 * itself is never handed out, so nothing calls it after it was closed.
 */
interface ScreenHandle<out O : AutoCloseable, out S> {
    /** The state of the object: its current one when the ViewModel was created, then each change. */
    val state: StateFlow<S>

    /** Calls a command of the object, as `ScreenViewModel.command` runs it. */
    fun command(block: suspend (O) -> Unit)

    /** As `ScreenViewModel.unheld`: for a call that may last as long as the screen. */
    fun unheld(block: suspend (O) -> Unit)
}
