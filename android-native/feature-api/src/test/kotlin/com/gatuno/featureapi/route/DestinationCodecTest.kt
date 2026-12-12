package com.gatuno.featureapi.route

import androidx.compose.material3.Text
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.navigation.toRoute
import com.gatuno.core.ffi.Destination
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class DestinationCodecTest {
    @get:Rule
    val compose = createComposeRule()

    /** One row per variant of `Destination`: #408 adds a row for each variant it adds. */
    private val table: List<Pair<Destination, Route>> =
        listOf(
            Destination.HOME to HomeRoute,
        )

    @Test
    fun every_variant_has_a_row() {
        assertEquals(Destination.entries.toSet(), table.map { it.first }.toSet())
    }

    @Test
    fun a_destination_round_trips_through_its_route() {
        table.forEach { (destination, route) ->
            assertEquals(route, DestinationCodec.toRoute(destination))
            assertEquals(destination, DestinationCodec.toDestination(route))
        }
    }

    @Test
    fun a_route_that_does_not_convert_gives_no_destination() {
        val unknown = object : Route {}
        assertNull(DestinationCodec.toDestination(unknown))
    }

    @Test
    fun a_route_survives_navigation_compose_saved_state() {
        val restoration = StateRestorationTester(compose)
        var controller: NavHostController? = null
        restoration.setContent {
            val navController = rememberNavController()
            controller = navController
            NavHost(navController = navController, startDestination = HomeRoute) {
                composable<HomeRoute> { Text(text = "home") }
            }
        }
        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()
        val entry = requireNotNull(controller?.currentBackStackEntry)
        assertEquals(HomeRoute, entry.toRoute<HomeRoute>())
        assertEquals(Destination.HOME, DestinationCodec.toDestination(entry.toRoute<HomeRoute>()))
    }
}
