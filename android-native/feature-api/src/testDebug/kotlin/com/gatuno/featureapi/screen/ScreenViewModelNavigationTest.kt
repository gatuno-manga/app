package com.gatuno.featureapi.screen

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.ProbeScreenState
import com.gatuno.featureapi.screen.probe.ProbeRoute
import com.gatuno.featureapi.screen.probe.ProbeScreenViewModel
import com.gatuno.testing.fakes.FakeProbeCore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** What holds the ViewModels of the back stack: the Activity in the app, replaceable here. */
private class Stores : ViewModelStoreOwner {
    override var viewModelStore = ViewModelStore()
        private set

    /** Forgets every ViewModel without clearing it, as the death of the process does. */
    fun die() {
        viewModelStore = ViewModelStore()
    }
}

/**
 * The ViewModel of a screen in a navigation-compose back stack: its owner is the
 * `NavBackStackEntry`, which keeps it over a configuration change, clears it when the entry is
 * removed and saves its inputs for a rebuild after process death.
 */
@RunWith(RobolectricTestRunner::class)
class ScreenViewModelNavigationTest {
    @get:Rule
    val compose = createComposeRule()

    private val core = FakeProbeCore()
    private val stores = Stores()
    private val restoration = StateRestorationTester(compose)
    private val viewModels = mutableListOf<ProbeScreenViewModel>()
    private var controller: NavHostController? = null

    /** The ViewModel each composition of the probe screen got, in order, repeats left out. */
    private fun seen(viewModel: ProbeScreenViewModel) {
        if (viewModels.lastOrNull() !== viewModel) viewModels += viewModel
    }

    @Composable
    private fun ProbeScreen() {
        val viewModel = screenViewModel(core, ::ProbeScreenViewModel)
        seen(viewModel)
        val state by viewModel.state.collectAsState()
        Text(text = "total ${state.total}")
    }

    private fun host(start: Int) {
        restoration.setContent {
            CompositionLocalProvider(LocalViewModelStoreOwner provides stores) {
                val navController = rememberNavController()
                controller = navController
                NavHost(navController = navController, startDestination = ProbeRoute(start)) {
                    composable<ProbeRoute> { ProbeScreen() }
                }
            }
        }
        compose.waitForIdle()
    }

    private fun navigator() = requireNotNull(controller)

    @Test
    fun `the first composition draws the state of the object built from the route`() {
        host(start = 4)

        compose.onNodeWithText("total 4").assertExists()
        assertEquals(
            ProbeScreenState(start = 4, total = 4),
            core.screens
                .single()
                .script.state,
        )
    }

    @Test
    fun `two entries of one destination have two ViewModels and two objects`() {
        host(start = 1)
        compose.runOnUiThread { navigator().navigate(ProbeRoute(2)) }
        compose.waitForIdle()

        compose.onNodeWithText("total 2").assertExists()
        assertEquals(2, viewModels.size)
        assertNotSame(viewModels[0], viewModels[1])
        assertEquals(listOf(1, 2), core.screens.map { it.script.state.start })
    }

    @Test
    fun `removing an entry closes its object and leaves the one under it open`() {
        host(start = 1)
        compose.runOnUiThread { navigator().navigate(ProbeRoute(2)) }
        compose.waitForIdle()
        val (under, top) = core.screens

        compose.runOnUiThread { navigator().popBackStack() }
        compose.waitForIdle()

        compose.onNodeWithText("total 1").assertExists()
        assertEquals(1, top.script.closeCount)
        assertEquals(0, top.script.subscriptionCount)
        assertFalse(under.script.closed)
        assertEquals(1, under.script.subscriptionCount)
    }

    @Test
    fun `a configuration change keeps the ViewModel and its object`() {
        host(start = 1)
        compose.runOnUiThread { viewModels.single().add(5) }
        val screen = core.screens.single()
        screen.script.state = ProbeScreenState(start = 1, total = 6)

        // The Activity is recreated from its saved state and keeps its ViewModel store.
        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()

        compose.onNodeWithText("total 6").assertExists()
        assertEquals(1, viewModels.size)
        assertSame(screen, core.screens.single())
        assertFalse(screen.script.closed)
        assertEquals(1, screen.script.subscriptionCount)
    }

    @Test
    fun `after process death the ViewModel is built again from the last saved inputs`() {
        host(start = 1)
        compose.runOnUiThread { viewModels.single().startAt(9) }
        compose.waitForIdle()

        // The saved state survives; no ViewModel and no Rust object does.
        stores.die()
        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()

        compose.onNodeWithText("total 9").assertExists()
        assertEquals(2, viewModels.size)
        assertNotSame(viewModels[0], viewModels[1])
        assertEquals(listOf(1, 9), core.screens.map { it.script.state.start })
        assertTrue(viewModels[1].state.value == ProbeScreenState(start = 9, total = 9))
    }
}
