package com.gatuno.designsystem.components.molecules

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.CloudOffIcon
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val IconSize = 18.dp

/**
 * A strip that says the app is offline and the data on screen is saved data. It slides in and out
 * (instantly when the system turns animations off), is announced when it appears, and is left out
 * of semantics while it collapses, because it is no longer true.
 */
@Composable
fun OfflineBanner(
    visibility: BannerVisibility,
    modifier: Modifier = Modifier,
) {
    val visible = visibility == BannerVisibility.Visible
    AnimatedVisibility(
        visible = visible,
        modifier = modifier,
        enter = expandVertically(),
        exit = shrinkVertically(),
    ) {
        val strip = Modifier.fillMaxWidth()
        BannerStrip(
            if (transition.targetState == EnterExitState.Visible) {
                strip.semantics(mergeDescendants = true) {
                    liveRegion = LiveRegionMode.Polite
                }
            } else {
                strip.clearAndSetSemantics {}
            },
        )
    }
}

@Composable
private fun BannerStrip(modifier: Modifier = Modifier) {
    val colors = LocalGatunoColors.current
    Row(
        modifier =
            modifier
                .background(colors.warning15.compositeOver(MaterialTheme.colorScheme.surface))
                .padding(horizontal = GatunoSpacing.lg, vertical = GatunoSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        Icon(CloudOffIcon, contentDescription = null, modifier = Modifier.size(IconSize), tint = colors.warning)
        Text(
            text = stringResource(R.string.offline_banner_message),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
    }
}
