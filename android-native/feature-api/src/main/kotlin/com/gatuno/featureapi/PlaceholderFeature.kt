package com.gatuno.featureapi

import androidx.annotation.StringRes
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.Destination

/**
 * The entry every feature starts as: it shows its title for the [destinations] it is given
 * and answers "no screen" for every other. A module with no screen yet is given none. A
 * feature replaces the delegate with its own entry.
 */
class PlaceholderFeature(
    override val id: String,
    @param:StringRes private val titleRes: Int,
    private val destinations: Set<Destination> = emptySet(),
) : FeatureEntry {
    override fun screen(destination: Destination): FeatureScreen? =
        if (destination in destinations) {
            { PlaceholderScreen(titleRes = titleRes) }
        } else {
            null
        }
}

/** The screen a stub feature shows until it has real content. */
@Composable
fun PlaceholderScreen(
    @StringRes titleRes: Int,
    modifier: Modifier = Modifier,
) {
    Text(text = stringResource(titleRes), modifier = modifier)
}
