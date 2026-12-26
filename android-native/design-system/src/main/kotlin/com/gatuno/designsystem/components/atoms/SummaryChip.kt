package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val VerticalPadding = 3.dp

/** A small outlined label that says one value. It takes no taps. */
@Composable
fun SummaryChip(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        modifier =
            modifier
                .border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(GatunoRadius.pill))
                .padding(horizontal = GatunoSpacing.sm, vertical = VerticalPadding),
        color = LocalGatunoColors.current.textSecondary,
        style = MaterialTheme.typography.labelSmall,
    )
}
