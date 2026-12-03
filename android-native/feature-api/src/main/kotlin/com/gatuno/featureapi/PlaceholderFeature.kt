package com.gatuno.featureapi

import androidx.annotation.StringRes
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable

/**
 * The entry every feature starts as: one route showing its title, one settings row and a
 * wipe that has nothing to delete. A feature replaces the delegate with its own entry.
 */
class PlaceholderFeature(
    override val id: String,
    @param:StringRes private val titleRes: Int,
) : FeatureEntry {
    override val settingsRows: List<SettingsRow> = listOf(SettingsRow(id, titleRes, route = id))

    override fun NavGraphBuilder.registerRoutes(navController: NavController) {
        composable(route = this@PlaceholderFeature.id) { PlaceholderScreen(titleRes = titleRes) }
    }

    override fun wipe(): Result<Unit> = Result.success(Unit)
}

/** The screen a stub feature shows until it has real content. */
@Composable
fun PlaceholderScreen(
    @StringRes titleRes: Int,
    modifier: Modifier = Modifier,
) {
    Text(text = stringResource(titleRes), modifier = modifier)
}
