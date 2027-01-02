package com.gatuno.testing.fakes

import com.gatuno.core.ffi.HomeScreen
import com.gatuno.core.ffi.HomeState
import com.gatuno.core.ffi.HomeStateListener
import com.gatuno.core.ffi.LatestReadsScreen
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.Subscription

/**
 * A [HomeScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#442). Set
 * `script.state` to move the screen to another state; `script.commands` has `retry` and `reload`,
 * and `script.closed` tells the ViewModel closed it.
 */
open class FakeHomeScreen(
    first: HomeState,
) : HomeScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): HomeState = script.state

    override fun subscribeState(listener: HomeStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun reload() = script.command<Unit>("reload")

    override fun retry() = script.command<Unit>("retry")

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/** A [com.gatuno.core.ffi.Home] whose `open` answers a new [FakeHomeScreen] in [first] for each call. */
open class FakeHomeObject(
    private val first: HomeState,
) : FakeHome() {
    private val created = mutableListOf<FakeHomeScreen>()

    /** Every screen object that was opened, in order. */
    val screens: List<FakeHomeScreen> get() = synchronized(this) { created.toList() }

    override fun open(): HomeScreen = synchronized(this) { FakeHomeScreen(first).also { created += it } }

    /** The history screen this object opens: the one a test drives. */
    var history: FakeLatestReadsScreen? = null

    override fun openLatestReads(): LatestReadsScreen = checkNotNull(history) { "No history was scripted." }
}
