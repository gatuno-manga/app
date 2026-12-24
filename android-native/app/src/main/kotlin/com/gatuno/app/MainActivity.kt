package com.gatuno.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.app.logs.ShareSheetLogExport
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.app.startup.Startup
import com.gatuno.app.startup.StartupHost
import com.gatuno.app.startup.StartupState
import com.gatuno.app.startup.SystemAppDataCleaner
import com.gatuno.app.startup.keepSplashWhile
import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureRegistry
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.HomeRoute

/**
 * Follows the init contract (#564): the system splash stays until the `Core` accessor answers,
 * then the app is shown, or the init-error screen.
 *
 * The app is the screen the registry returns for the home destination, in a navigation-compose
 * host whose one route is the home route, so the screen's owner is a `NavBackStackEntry`.
 * The back stack, the tabs and `open(destination)` are the host of #398, which takes the `Core`.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val registry = FeatureRegistry.load()
        val home =
            requireNotNull(registry.screen(Destination.Home)) {
                "No feature shows the home destination: ${registry.ids}"
            }
        val startup =
            Startup(ProcessCoreStart(applicationContext), ShareSheetLogExport(this), SystemAppDataCleaner(this))
        setContent {
            StartupHost(startup) { core ->
                val navController = rememberNavController()
                NavHost(navController = navController, startDestination = HomeRoute) {
                    composable<HomeRoute> { home(ScreenContext(core)) }
                }
            }
        }
        keepSplashWhile { startup.state == StartupState.Starting }
    }
}
