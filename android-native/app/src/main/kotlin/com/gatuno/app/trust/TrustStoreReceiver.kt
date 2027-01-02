package com.gatuno.app.trust

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.security.KeyChain

/**
 * The system's word that a CA was installed, removed or switched off. It is registered at run time
 * by the process it is about: the system does not deliver it to a receiver of the manifest
 * ("Background execution not allowed"). A process that is cached gets it only once it is used
 * again, which [CaChangeRestart] does not wait for.
 */
internal class TrustStoreReceiver(
    private val caChange: CaChangeRestart,
) : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        if (intent.action != KeyChain.ACTION_TRUST_STORE_CHANGED) return
        val pending = goAsync()
        caChange.storeChanged { pending.finish() }
    }

    fun register(context: Context) {
        // Not exported: the sender is the system, which reaches such a receiver too.
        context.registerReceiver(
            this,
            IntentFilter(KeyChain.ACTION_TRUST_STORE_CHANGED),
            Context.RECEIVER_NOT_EXPORTED,
        )
    }
}
