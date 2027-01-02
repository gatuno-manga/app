package com.gatuno.featureapi.window

import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

/** Two screens that ask for the bars, each with the lifecycle the shell would give it. */
@RunWith(RobolectricTestRunner::class)
class SystemBarBackgroundTest {
    // Not the Compose rule: it fails for what an earlier test of the module threw on purpose.
    private val controller = Robolectric.buildActivity(ComponentActivity::class.java).setup()
    private val background get() = SystemBarBackgrounds.of(controller.get().window)
    private val navigation get() = SystemBarBackgrounds.ofNavigation(controller.get().window)

    private class Page(
        color: Color,
    ) : LifecycleOwner {
        override val lifecycle = LifecycleRegistry(this)
        var color by mutableStateOf(color)
        var shown by mutableStateOf(true)
        var statusOnly by mutableStateOf(false)

        fun move(state: Lifecycle.State) {
            lifecycle.currentState = state
        }
    }

    private val first = Page(Color.Black)
    private val second = Page(Color.White)

    @Composable
    private fun Draw(page: Page) {
        if (page.shown) {
            CompositionLocalProvider(LocalLifecycleOwner provides page) {
                if (page.statusOnly) StatusBarBackground(page.color) else SystemBarBackground(page.color)
            }
        }
    }

    private fun change(block: () -> Unit) {
        block()
        ShadowLooper.idleMainLooper()
    }

    private fun show(
        firstState: Lifecycle.State,
        secondState: Lifecycle.State,
    ) = change {
        first.move(firstState)
        second.move(secondState)
        controller.get().setContent {
            Draw(first)
            Draw(second)
        }
    }

    @Test
    fun `a page that is only created decides nothing, and it does once it starts`() {
        show(Lifecycle.State.CREATED, Lifecycle.State.CREATED)
        assertNull(background)

        change { first.move(Lifecycle.State.STARTED) }
        assertEquals(Color.Black, background)

        change { first.move(Lifecycle.State.CREATED) }
        assertNull(background)
    }

    @Test
    fun `the page that started last decides, and the other one again when it stops or leaves`() {
        show(Lifecycle.State.RESUMED, Lifecycle.State.CREATED)
        change { second.move(Lifecycle.State.STARTED) }
        assertEquals(Color.White, background)

        change { second.move(Lifecycle.State.CREATED) }
        assertEquals(Color.Black, background)

        change { second.move(Lifecycle.State.STARTED) }
        change { second.shown = false }
        assertEquals(Color.Black, background)

        change { first.shown = false }
        assertNull(background)
    }

    @Test
    fun `a page that changes its colour does not take the turn of a later one`() {
        show(Lifecycle.State.RESUMED, Lifecycle.State.RESUMED)
        change { first.color = Color.Red }
        assertEquals(Color.White, background)

        change { second.color = Color.Blue }
        assertEquals(Color.Blue, background)

        change { second.shown = false }
        assertEquals(Color.Red, background)
    }

    @Test
    fun `a page that asks for the status bar alone leaves the navigation bar as it is`() {
        second.statusOnly = true
        show(Lifecycle.State.RESUMED, Lifecycle.State.RESUMED)
        assertEquals(Color.White to Color.Black, background to navigation)

        change { first.shown = false }
        assertEquals(Color.White, background)
        assertNull(navigation)

        change { second.statusOnly = false }
        assertEquals(Color.White, navigation)
    }

    @Test
    fun `another window is not asked for anything`() {
        show(Lifecycle.State.RESUMED, Lifecycle.State.CREATED)

        val other = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()

        assertNull(SystemBarBackgrounds.of(other.window))
        assertEquals(Color.Black, background)
    }
}
