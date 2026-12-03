package com.gatuno.testing

import android.content.Context
import androidx.annotation.StringRes
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.rememberNavController
import androidx.test.core.app.ApplicationProvider

/** Resolves a string resource the way the screen under test does, for assertions. */
fun stringRes(
    @StringRes id: Int,
): String = ApplicationProvider.getApplicationContext<Context>().getString(id)

/**
 * Hosts [builder]'s routes in a `NavHost` starting at [startDestination]. The builder
 * receives the controller so a test can register routes that navigate.
 */
fun ComposeContentTestRule.setContentWithNavHost(
    startDestination: String,
    builder: NavGraphBuilder.(NavController) -> Unit,
) {
    setContent {
        val navController = rememberNavController()
        NavHost(navController = navController, startDestination = startDestination) {
            builder(navController)
        }
    }
}
