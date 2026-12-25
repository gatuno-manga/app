package com.gatuno.testing.fakes

import com.gatuno.core.ffi.DownloadNetwork
import com.gatuno.core.ffi.DownloadRule
import com.gatuno.core.ffi.DownloadRuleType
import com.gatuno.core.ffi.DownloadRulesPhase
import com.gatuno.core.ffi.DownloadRulesScreen
import com.gatuno.core.ffi.DownloadRulesState
import com.gatuno.core.ffi.DownloadRulesStateListener
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.Subscription

/** The state of a rules page whose types in [overMobile] may use mobile data. */
fun downloadRules(
    vararg overMobile: DownloadRuleType,
    phase: DownloadRulesPhase = DownloadRulesPhase.READY,
): DownloadRulesState {
    val network = { type: DownloadRuleType ->
        if (type in overMobile) DownloadNetwork.WIFI_AND_MOBILE else DownloadNetwork.WIFI_ONLY
    }
    return DownloadRulesState(phase, DownloadRuleType.entries.map { DownloadRule(it, network(it)) }, 0u)
}

/** A [DownloadRulesScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#467). */
open class FakeDownloadRulesScreen(
    first: DownloadRulesState = downloadRules(),
) : DownloadRulesScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): DownloadRulesState = script.state

    override fun subscribeState(listener: DownloadRulesStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun choose(
        bookType: DownloadRuleType,
        network: DownloadNetwork,
    ) = script.command<Unit>("choose", bookType, network)

    override fun close() = script.close()
}
