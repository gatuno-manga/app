package com.gatuno.features.settings.components.atoms

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The caption over a group of rows. It is only seen: the rows carry their own names (`SET-A2`). */
@Composable
internal fun SectionCaption(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        modifier = modifier.padding(top = GatunoSpacing.lg, bottom = GatunoSpacing.xs).clearAndSetSemantics {},
        style = MaterialTheme.typography.labelMedium,
        color = LocalGatunoColors.current.textSecondary,
    )
}
