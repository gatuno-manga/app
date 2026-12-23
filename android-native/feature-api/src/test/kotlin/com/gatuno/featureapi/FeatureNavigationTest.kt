package com.gatuno.featureapi

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.navigation.compose.composable
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Destination
import com.gatuno.testing.FakeCore
import com.gatuno.testing.setContentWithNavHost
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * The sample for Compose UI tests: render a screen under Robolectric, click, assert on
 * semantics. Copy this shape for a screen's test; assert on text, tags and roles, not pixels
 * (docs/decisions/0003).
 */
@RunWith(RobolectricTestRunner::class)
class FeatureNavigationTest {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun clicking_the_button_navigates_to_the_second_route() {
        compose.setContentWithNavHost(startDestination = "a") { navController ->
            composable("a") { RouteA(onNext = { navController.navigate("b") }) }
            composable("b") { Text(text = "route b") }
        }

        compose.onNodeWithText("route a").assertExists()
        compose.onNodeWithTag("next").performClick()
        compose.onNodeWithText("route b").assertExists()
        compose.onNodeWithText("route a").assertDoesNotExist()
    }

    @Test
    fun a_placeholder_screen_shows_its_title() {
        compose.setContent { PlaceholderScreen(titleRes = android.R.string.ok) }

        compose.onNodeWithText(stringRes(android.R.string.ok)).assertExists()
    }

    @Test
    fun a_placeholder_shows_its_title_for_its_destinations_and_no_screen_for_others() {
        val owner = PlaceholderFeature("a", android.R.string.ok, setOf(Destination.HOME))
        val none = PlaceholderFeature("b", android.R.string.ok)
        assertNull(none.screen(Destination.HOME))
        val screen = requireNotNull(owner.screen(Destination.HOME))
        compose.setContent { screen(ScreenContext(FakeCore())) }
        compose.onNodeWithText(stringRes(android.R.string.ok)).assertExists()
    }

    @Test
    fun a_screen_receives_the_core_of_its_context() {
        val core = FakeCore()
        var received: Core? = null
        val screen: FeatureScreen = { context ->
            received = context.core
            Text(text = "screen")
        }
        compose.setContent { screen(ScreenContext(core)) }
        compose.waitForIdle()
        assertSame(core, received)
        assertEquals(TabReselected.None, ScreenContext(core).tabReselected)
    }

    @Test
    fun a_tab_root_screen_receives_one_reselected_signal() {
        val seen = mutableListOf<Int>()
        val core = FakeCore()
        val root: FeatureScreen = { context ->
            LaunchedEffect(context.tabReselected.count) { seen += context.tabReselected.count }
            Text(text = "root")
        }
        compose.setContent {
            var count by remember { mutableIntStateOf(0) }
            Column {
                root(ScreenContext(core, TabReselected(count)))
                Button(onClick = { count++ }, modifier = Modifier.testTag("reselect")) { Text(text = "tap") }
            }
        }
        compose.onNodeWithTag("reselect").performClick()
        compose.waitForIdle()
        assertEquals(listOf(0, 1), seen)
    }
}

@Composable
private fun RouteA(
    onNext: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier) {
        Text(text = "route a")
        Button(onClick = onNext, modifier = Modifier.testTag("next")) { Text(text = "next") }
    }
}
