package com.gatuno.app.trust

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Looper
import android.security.KeyChain
import androidx.test.core.app.ApplicationProvider
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

@RunWith(RobolectricTestRunner::class)
class TrustStoreReceiverTest {
    private val context: Context = ApplicationProvider.getApplicationContext()

    @Test
    fun `the system's broadcast of a changed CA store reaches the registered receiver`() {
        var store = emptySet<String>()
        var ended = 0
        val process =
            object : TrustingProcess {
                override fun cas() = store

                override fun now() = 0L

                override val idle = true

                override suspend fun settle() = Unit

                override suspend fun mayEnd() = true

                override fun cover(front: Activity) = Unit

                override suspend fun beforeEnd() = Unit

                override fun end() {
                    ended++
                }
            }
        val caChange = CaChangeRestart(CoroutineScope(Dispatchers.Unconfined), Dispatchers.Unconfined, process)
        caChange.remember()
        TrustStoreReceiver(caChange).register(context)
        store = setOf("user:0a.0 ab")

        context.sendBroadcast(Intent(KeyChain.ACTION_TRUST_STORE_CHANGED))
        shadowOf(Looper.getMainLooper()).idle()
        // The wait before the end is a real one here.
        Thread.sleep(UNSEEN_MILLIS * 2)
        shadowOf(Looper.getMainLooper()).idle()

        assertEquals(1, ended)
    }
}
