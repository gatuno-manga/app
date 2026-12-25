package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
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
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.LoadingIndicator
import com.gatuno.designsystem.components.atoms.LoadingSize
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The row appended to a list while the next page loads, or after it failed, which it announces. */
@Composable
fun LoadMoreFooter(
    state: LoadMoreState,
    modifier: Modifier = Modifier,
) {
    val rowModifier = modifier.fillMaxWidth().padding(GatunoSpacing.lg)
    when (state) {
        LoadMoreState.Loading ->
            Box(rowModifier, contentAlignment = Alignment.Center) {
                LoadingIndicator(LoadingSize.Small)
            }
        is LoadMoreState.Failed ->
            Column(
                modifier = rowModifier,
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
            ) {
                Text(
                    text = state.message,
                    // On the text itself: a live region is announced only by the node that holds the text.
                    modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                    style = MaterialTheme.typography.bodySmall,
                    color = LocalGatunoColors.current.textSecondary,
                    textAlign = TextAlign.Center,
                )
                AppOutlinedButton(ButtonLabel(stringResource(R.string.error_retry)), state.onRetry)
            }
    }
}
