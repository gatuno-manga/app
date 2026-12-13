package com.gatuno.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureRegistry
import com.gatuno.featureapi.TabReselected
import com.gatuno.featureapi.route.HomeRoute

/**
 * Shows the screen the registry returns for the home destination, in a navigation-compose
 * host whose one route is the home route, so the screen's owner is a `NavBackStackEntry`.
 * The back stack, the tabs and `open(destination)` are the host of #398.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val registry = FeatureRegistry.load()
        val home =
            requireNotNull(registry.screen(Destination.HOME)) {
                "No feature shows the home destination: ${registry.ids}"
            }
        setContent {
            val navController = rememberNavController()
            NavHost(navController = navController, startDestination = HomeRoute) {
                composable<HomeRoute> { home(TabReselected.None) }
            }
        }
    }
}
