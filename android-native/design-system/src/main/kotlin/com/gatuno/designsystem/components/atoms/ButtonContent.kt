package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.theme.GatunoSpacing

private val IconSize = 18.dp
private val IndicatorSize = 20.dp
private val IndicatorStroke = 2.dp

internal const val LOADING_ALPHA = 0.6f
internal const val DISABLED_ALPHA = 0.38f
internal const val DISABLED_CONTAINER_ALPHA = 0.12f

/** The 48 dp minimum height of every text-carrying button. */
internal val ButtonMinHeight = 48.dp

/**
 * The label and optional icon of a button. While [loading] they stay laid out but invisible, so the
 * button keeps its width, and the indicator is drawn over them in the label colour. The label stays
 * in the semantics tree as the accessible name.
 */
@Composable
internal fun ButtonContent(
    label: ButtonLabel,
    state: ButtonState,
) {
    val loading = state == ButtonState.Loading
    // The minimum width keeps a very short label from growing the button when the indicator replaces it.
    Box(modifier = Modifier.widthIn(min = IndicatorSize), contentAlignment = Alignment.Center) {
        Row(
            modifier = Modifier.alpha(if (loading) 0f else 1f),
            horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (label.icon != null) {
                Icon(imageVector = label.icon, contentDescription = null, modifier = Modifier.size(IconSize))
            }
            // Centred when a large font wraps it.
            Text(text = label.text, modifier = label.spoken(), textAlign = TextAlign.Center)
        }
        if (loading) {
            CircularProgressIndicator(
                modifier = Modifier.size(IndicatorSize),
                color = LocalContentColor.current,
                strokeWidth = IndicatorStroke,
            )
        }
    }
}

private fun ButtonLabel.spoken(): Modifier =
    if (spokenName == null) Modifier else Modifier.clearAndSetSemantics { contentDescription = spokenName }

/** Reports the busy state to accessibility services; the button role comes from the Material button. */
@Composable
internal fun Modifier.loadingSemantics(state: ButtonState): Modifier {
    val description = if (state == ButtonState.Loading) stringResource(R.string.common_loading) else null
    return semantics {
        role = Role.Button
        if (description != null) stateDescription = description
    }
}
