package com.gatuno.features.home.components.molecules

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.home.HomeLayout
import com.gatuno.features.home.R
import com.gatuno.designsystem.R as DesignR

/** The height of a line that holds a text button, with or without one. */
private val LineHeight = 48.dp

/** The label of a text button is inset by its own padding, so the line ends that much later. */
private fun Modifier.line(layout: HomeLayout): Modifier =
    fillMaxWidth().padding(start = layout.edge, end = layout.edge - GatunoSpacing.md).heightIn(min = LineHeight)

/**
 * `Core/Molecule/Seção/Cabeçalho`: the heading of a section and, when [onViewAll] is given, "View
 * all" in a 48 dp target. A screen reader hears the section in the name of the link, because
 * there are two of them (`HOME-A3`).
 */
@Composable
internal fun SectionHeader(
    title: String,
    layout: HomeLayout,
    onViewAll: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val typography = MaterialTheme.typography
    Row(modifier.line(layout), verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = title,
            modifier = Modifier.weight(1f).semantics { heading() },
            style = if (layout.compact) typography.titleLarge else typography.headlineSmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
        if (onViewAll != null) {
            val name = stringResource(R.string.home_home_view_all_of, title)
            AppTextButton(
                label = ButtonLabel(stringResource(R.string.home_home_view_all)),
                onClick = onViewAll,
                modifier = Modifier.semantics { contentDescription = name },
                tone = AppTextButtonTone.Primary,
            )
        }
    }
}

/**
 * The quiet line of a section whose refresh failed and whose books are kept (`HOME-G3`). It is
 * announced when it appears. [retry] is the look of its Retry.
 */
@Composable
internal fun RefreshFailedLine(
    layout: HomeLayout,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    retry: ButtonState = ButtonState.Enabled,
) {
    Row(
        modifier = modifier.line(layout),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = stringResource(R.string.home_home_refresh_failed),
            // On the text itself: a live region is announced only by the node that holds the text.
            modifier = Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
            style = MaterialTheme.typography.bodySmall,
            color = LocalGatunoColors.current.textSecondary,
        )
        AppTextButton(
            label = ButtonLabel(stringResource(DesignR.string.error_retry)),
            onClick = onRetry,
            tone = AppTextButtonTone.Primary,
            state = retry,
        )
    }
}
