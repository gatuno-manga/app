package com.gatuno.features.home.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.designsystem.window.WindowClass
import com.gatuno.features.home.HomeActions
import com.gatuno.features.home.HomeContent
import com.gatuno.features.home.R

private val IconSize = 64.dp

/** The server has no book (`HOME-C10`): the message over the call to action, which is its action. */
@Composable
internal fun HomeEmpty(
    content: HomeContent,
    window: WindowClass,
    actions: HomeActions,
    modifier: Modifier = Modifier,
) {
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Column(
            modifier = Modifier.verticalScroll(rememberScrollState()).padding(window.edge),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x3l),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            EmptyMessage()
            RequestCallToAction(content, actions)
        }
    }
}

@Composable
private fun EmptyMessage(modifier: Modifier = Modifier) {
    Column(
        modifier = modifier.padding(GatunoSpacing.x2l),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        // Decorative: the message says it.
        Icon(ShellIcons.Browse, null, Modifier.size(IconSize), LocalGatunoColors.current.textMuted)
        Text(
            text = stringResource(R.string.home_home_empty),
            // On the text itself: a live region is announced only by the node that holds the text.
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            style = MaterialTheme.typography.bodyLarge,
            color = LocalGatunoColors.current.textSecondary,
            textAlign = TextAlign.Center,
        )
    }
}
