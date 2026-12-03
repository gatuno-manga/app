package com.gatuno.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.rememberNavController
import com.gatuno.featureapi.FeatureRegistry

/** Hosts the navigation graph assembled from every discovered feature (#348). */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val registry = FeatureRegistry.load()
        require(HOME in registry.ids) { "The home feature is not registered: ${registry.ids}" }
        setContent {
            val navController = rememberNavController()
            NavHost(navController = navController, startDestination = HOME) {
                registry.registerRoutes(this, navController)
            }
        }
    }

    private companion object {
        const val HOME = "home"
    }
}
