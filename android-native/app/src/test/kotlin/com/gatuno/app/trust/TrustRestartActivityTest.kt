package com.gatuno.app.trust

import android.os.Looper
import org.junit.After
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.time.Duration

@RunWith(RobolectricTestRunner::class)
class TrustRestartActivityTest {
    private fun shown(asked: () -> Unit = { TrustRestartActivity.asked = true }): TrustRestartActivity {
        TrustRestartActivity.asked = false
        asked()
        return Robolectric.buildActivity(TrustRestartActivity::class.java).setup().get()
    }

    @After
    fun forget() {
        TrustRestartActivity.asked = false
    }

    @Test
    fun `a process that did not ask for it closes it at once`() = assertTrue(shown(asked = {}).isFinishing)

    @Test
    fun `back does not uncover the app`() {
        val cover = shown()

        cover.onBackPressedDispatcher.onBackPressed()

        assertFalse(cover.isFinishing)
    }

    @Test
    fun `it gives up when the process did not end`() {
        val cover = shown()
        assertFalse(cover.isFinishing)

        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(6))

        assertTrue(cover.isFinishing)
    }
}
