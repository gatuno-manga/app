package com.gatuno.app.shell

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.rules.ActivityScenarioRule
import com.gatuno.app.ComposeHostRule
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.GlobalState
import com.gatuno.core.ffi.NavigationState
import com.gatuno.core.ffi.ReturnTarget
import org.junit.Rule
import org.junit.rules.RuleChain
import org.junit.rules.TestRule
import org.robolectric.annotation.Config

/**
 * Base of the shell tests: an Activity compose rule, and helpers that act as a screen or the system
 * would. The window is wider than any width a test asks for, so the width a test sets is the one used.
 */
@Suppress("AbstractClassCanBeConcreteClass") // Only a base of tests.
@Config(qualifiers = "w1000dp-h900dp")
internal abstract class ShellTest {
    protected val fixture = ShellFixture()
    protected val app get() = fixture.app

    private val host = ComposeHostRule()
    protected val compose: AndroidComposeTestRule<ActivityScenarioRule<ComponentActivity>, ComponentActivity> =
        createAndroidComposeRule<ComponentActivity>()

    @get:Rule
    val chain: TestRule = RuleChain.outerRule(host).around(compose)

    protected fun screen(name: String): SemanticsNodeInteraction = compose.onNodeWithText("screen $name")

    protected fun tab(label: String): SemanticsNodeInteraction = compose.onNodeWithContentDescription(label)

    protected fun back() {
        compose.runOnUiThread { compose.activity.onBackPressedDispatcher.onBackPressed() }
        compose.waitForIdle()
    }

    protected fun open(
        from: String,
        destination: Destination,
    ) {
        compose.runOnUiThread {
            fixture.screens.contexts
                .getValue(from)
                .navigator
                .open(destination)
        }
        compose.waitForIdle()
    }

    protected fun signedIn(
        from: String,
        returnTo: ReturnTarget?,
    ) {
        compose.runOnUiThread {
            fixture.screens.contexts
                .getValue(from)
                .navigator
                .signedIn(returnTo)
        }
        compose.waitForIdle()
    }

    protected fun tell(next: NavigationState) {
        compose.runOnUiThread { app.tell(next) }
        compose.waitForIdle()
    }

    protected fun tellGlobal(next: GlobalState) {
        compose.runOnUiThread { app.tellGlobal(next) }
        compose.waitForIdle()
    }

    protected fun tapTab(label: String) {
        tab(label).performClick()
        compose.waitForIdle()
    }
}
