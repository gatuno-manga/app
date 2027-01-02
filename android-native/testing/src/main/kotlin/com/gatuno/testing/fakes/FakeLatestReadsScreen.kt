package com.gatuno.testing.fakes

import com.gatuno.core.ffi.LatestReadsScreen
import com.gatuno.core.ffi.LatestReadsState
import com.gatuno.core.ffi.LatestReadsStateListener
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.Subscription

/**
 * A [LatestReadsScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#132).
 * `script.commands` has `older`, `retry`, `shown` and `hidden`.
 */
open class FakeLatestReadsScreen(
    first: LatestReadsState,
) : LatestReadsScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): LatestReadsState = script.state

    override fun subscribeState(listener: LatestReadsStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun older() = script.command<Unit>("older")

    override fun retry() = script.command<Unit>("retry")

    override fun shown() = script.command<Unit>("shown")

    override fun hidden() = script.command<Unit>("hidden")

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}
