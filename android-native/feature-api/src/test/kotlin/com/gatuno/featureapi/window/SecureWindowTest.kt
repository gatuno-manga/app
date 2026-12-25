package com.gatuno.featureapi.window

import android.view.Window
import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

/** Two screens of two tabs in one window, as the shell keeps them composed. */
@RunWith(RobolectricTestRunner::class)
class SecureWindowTest {
    // Not the Compose rule: it fails for what an earlier test of the module threw on purpose.
    private val controller = Robolectric.buildActivity(ComponentActivity::class.java).setup()

    private var home by mutableStateOf(false)
    private var library by mutableStateOf(false)

    private val Window.secure get() = attributes.flags and FLAG_SECURE != 0
    private val secured get() = controller.get().window.secure

    private fun show() =
        controller.get().setContent {
            if (home) SecureWindow()
            if (library) SecureWindow()
        }

    private fun change(block: () -> Unit) {
        block()
        ShadowLooper.idleMainLooper()
    }

    private fun bothOpen() {
        show()
        change { home = true }
        change { library = true }
        assertTrue(secured)
    }

    @Test
    fun `the window stays secure until the last page leaves, the first one first`() {
        bothOpen()

        change { home = false }
        assertTrue(secured)
        change { library = false }
        assertFalse(secured)
    }

    @Test
    fun `the window stays secure until the last page leaves, the last one first`() {
        bothOpen()

        change { library = false }
        assertTrue(secured)
        change { home = false }
        assertFalse(secured)
    }

    @Test
    fun `a flag nobody holds here stays after both pages`() {
        controller.get().window.addFlags(FLAG_SECURE)
        bothOpen()

        change { home = false }
        change { library = false }

        assertTrue(secured)
    }

    @Test
    fun `a hold released twice takes nothing from another`() {
        val window = controller.get().window
        val first = SecureWindows.hold(window)
        val second = SecureWindows.hold(window)
        first.release()
        first.release()
        assertTrue(window.secure)
        second.release()
        assertFalse(window.secure)
    }

    @Test
    fun `the window of a recreated Activity is secure while a page needs it`() {
        show()
        change { home = true }
        val before = controller.get().window
        assertTrue(before.secure)

        controller.recreate()
        val after = controller.get().window
        assertNotSame(before, after)
        assertFalse(after.secure)
        change { show() }
        assertTrue(after.secure)

        change { home = false }
        assertFalse(after.secure)
    }
}
