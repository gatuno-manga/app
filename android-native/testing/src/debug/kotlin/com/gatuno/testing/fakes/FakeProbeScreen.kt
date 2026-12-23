package com.gatuno.testing.fakes

import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.ProbeScreen
import com.gatuno.core.ffi.ProbeScreenState
import com.gatuno.core.ffi.ProbeScreenStateListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.testing.FakeCore

// The probe screen object exists in the debug bindings only, so its fake is in the debug source
// set: the main source set names no probe member and compiles against the release bindings too.

/** A [ProbeScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads. */
open class FakeProbeScreen(
    first: ProbeScreenState,
) : ProbeScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): ProbeScreenState = script.state

    override fun subscribeState(listener: ProbeScreenStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun add(amount: Int) = script.command<Unit>("add", amount)

    override fun close() = script.close()
}

/** A [FakeCore] whose probe accessor answers a new [FakeProbeScreen] for each call. */
class FakeProbeCore : FakeCore() {
    private val created = mutableListOf<FakeProbeScreen>()

    /** Every probe screen that was asked for, in order. */
    val screens: List<FakeProbeScreen> get() = created.toList()

    override fun probeScreen(start: Int): ProbeScreen =
        FakeProbeScreen(ProbeScreenState(start = start, total = start)).also { created += it }
}
