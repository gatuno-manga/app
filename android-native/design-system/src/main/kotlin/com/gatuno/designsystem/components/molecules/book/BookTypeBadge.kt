package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing

private val BadgePaddingHorizontal = GatunoSpacing.sm
private val BadgePaddingVertical = 2.dp
private val SmallestBadgeText: TextUnit = 6.sp

/**
 * The kind of a book as text on a `color/primary` pill. Over a cover it sits at the top-start
 * corner. A kind that does not fit the width it is given scales its text down instead of being
 * truncated. It says nothing apart from the molecule that holds it.
 */
@Composable
fun BookTypeBadge(
    kind: BookKind,
    modifier: Modifier = Modifier,
) {
    val style = MaterialTheme.typography.labelSmall
    Text(
        text = stringResource(kind.label),
        modifier =
            modifier
                .background(MaterialTheme.colorScheme.primary, RoundedCornerShape(GatunoRadius.sm))
                .padding(horizontal = BadgePaddingHorizontal, vertical = BadgePaddingVertical),
        color = MaterialTheme.colorScheme.onPrimary,
        style = style,
        maxLines = 1,
        autoSize = TextAutoSize.StepBased(minFontSize = SmallestBadgeText, maxFontSize = style.fontSize),
    )
}
