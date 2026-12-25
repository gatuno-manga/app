package com.gatuno.features.browse.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.molecules.EmptyAction
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val IconSize = 64.dp
private val MaxWidth = 480.dp

/** `App/Molecule/Vista vazia` of the books list: an icon over one announced sentence, and an [action] if any. */
@Composable
internal fun BooksMessage(
    icon: ImageVector,
    text: String,
    modifier: Modifier = Modifier,
    action: EmptyAction? = null,
) {
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Column(
            modifier = Modifier.verticalScroll(rememberScrollState()).widthIn(max = MaxWidth).padding(GatunoSpacing.lg),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            // Decorative: the sentence says it.
            Icon(icon, null, Modifier.size(IconSize), LocalGatunoColors.current.textMuted)
            Text(
                text = text,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                style = MaterialTheme.typography.bodyLarge,
                color = LocalGatunoColors.current.textSecondary,
                textAlign = TextAlign.Center,
            )
            if (action != null) AppOutlinedButton(action.label, action.onClick, state = action.state)
        }
    }
}
