package com.gatuno.testing.fakes

import com.gatuno.core.ffi.Subscription

/**
 * What a fake screen object is built on (#587). The fake itself subclasses the generated class
 * through its `NoHandle` constructor, as every fake here does, and hands each override to one
 * of these:
 *
 * ```
 * class FakeBookScreen(first: BookState) : BookScreen(NoHandle) {
 *     val script = FakeScreenObject(first)
 *
 *     override fun state() = script.state
 *     override fun subscribeState(listener: BookStateListener) = script.subscribe(listener::value, listener::closed)
 *     override fun retry() = script.command("retry")
 *     override suspend fun download(chapter: ChapterId): Receipt = script.command("download", chapter)
 *     override fun close() = script.close()
 * }
 * ```
 *
 * A test sets [state], reads [commands], scripts a command with [answer] and reads [closed].
 * Check that a ViewModel closes it with `assertClosesItsHandles`.
 */
class FakeScreenObject<S>(
    first: S,
) {
    private val listeners = mutableListOf<Listener<S>>()
    private val received = mutableListOf<Command>()
    private val answers = mutableMapOf<String, () -> Any?>()
    private var closes = 0

    /** One call of a command: its name and its arguments, in order. */
    data class Command(
        val name: String,
        val arguments: List<Any?>,
    )

    /** The state of the object. Setting it tells every subscriber, as a change in Rust does. */
    var state: S = first
        get() = synchronized(this) { field }
        set(value) {
            val told = synchronized(this) { listeners.toList().also { field = value } }
            told.forEach { it.onValue(value) }
        }

    /** Every command the object received, in order. */
    val commands: List<Command> get() = synchronized(this) { received.toList() }

    /** Whether the object was closed. */
    val closed: Boolean get() = closeCount > 0

    /** How many times the object was closed: a ViewModel closes it once. */
    val closeCount: Int get() = synchronized(this) { closes }

    /** How many subscriptions to the state were made and not cancelled yet. */
    val subscriptionCount: Int get() = synchronized(this) { listeners.size }

    /**
     * The `subscribe…` call of the fake: [onValue] is told the current state at once and then
     * each change, until the answered subscription is cancelled.
     */
    fun subscribe(
        onValue: (S) -> Unit,
        onClosed: () -> Unit,
    ): Subscription {
        val listener = Listener(onValue, onClosed)
        val current = synchronized(this) { state.also { listeners += listener } }
        onValue(current)
        return Leaving { synchronized(this) { listeners -= listener } }
    }

    /** Tells every subscriber that no state follows, as Rust does when the value is gone. */
    fun end() {
        synchronized(this) { listeners.toList() }.forEach { it.onClosed() }
    }

    /**
     * Makes [answer] what every later call of the command [name] answers: it returns the
     * result, or throws the typed error of the command.
     */
    fun answer(
        name: String,
        answer: () -> Any?,
    ) {
        synchronized(this) { answers[name] = answer }
    }

    /**
     * A command of the fake: notes the call and answers what the test scripted for [name]. A
     * command with no script answers `Unit`, so one that returns a value needs a script.
     */
    fun <T> command(
        name: String,
        vararg arguments: Any?,
    ): T {
        val answer =
            synchronized(this) {
                received += Command(name, arguments.toList())
                answers[name]
            }
        // The script is found by name, so its type is the test's to get right: a wrong one
        // fails the test with a ClassCastException at the call of the command.
        @Suppress("UNCHECKED_CAST")
        return (if (answer == null) Unit else answer()) as T
    }

    /** The `close` of the fake. */
    fun close() {
        synchronized(this) { closes++ }
    }

    private class Listener<S>(
        val onValue: (S) -> Unit,
        val onClosed: () -> Unit,
    )

    /** The subscription of one listener: cancelling it stops the calls. */
    private class Leaving(
        private val leave: () -> Unit,
    ) : FakeSubscription() {
        override fun cancel() {
            super.cancel()
            leave()
        }
    }
}
