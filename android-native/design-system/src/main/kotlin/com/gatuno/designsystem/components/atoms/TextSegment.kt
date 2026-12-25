package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.CheckIcon
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val SegmentMinHeight = 48.dp
private val CheckSize = 18.dp

/**
 * A choice of a segmented control that is a short text; the chosen one has a check too. The text
 * wraps when a large font leaves no room for it. The control around it is the radio group, and draws
 * a disabled one fainter as a whole.
 */
@Composable
fun TextSegment(
    text: String,
    chosen: Boolean,
    onChoose: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    Row(
        modifier =
            modifier
                .heightIn(min = SegmentMinHeight)
                .selectable(chosen, enabled, Role.RadioButton, onClick = onChoose)
                .then(if (chosen) Modifier.background(LocalGatunoColors.current.primary40) else Modifier)
                .padding(horizontal = GatunoSpacing.xs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm, Alignment.CenterHorizontally),
    ) {
        val ink = MaterialTheme.colorScheme.onSurface
        if (chosen) Icon(CheckIcon, null, Modifier.size(CheckSize), ink)
        Text(
            text = text,
            modifier = Modifier.weight(1f, fill = false),
            style = MaterialTheme.typography.labelLarge,
            color = ink,
            textAlign = TextAlign.Center,
        )
    }
}
