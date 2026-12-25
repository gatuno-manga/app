package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.theme.GatunoSpacing

private val BarHeight = 64.dp

/** The back action of a top bar: what a screen reader says, and what a tap does. */
data class BackAction(
    val contentDescription: String,
    val onClick: () -> Unit,
)

/**
 * The top bar of a screen: a [title], an optional [back] action and a slot for [actions] on the
 * right. It takes the status bar inset, so a screen draws it first and edge to edge.
 */
@Composable
fun AppTopBar(
    title: String,
    modifier: Modifier = Modifier,
    back: BackAction? = null,
    actions: @Composable RowScope.() -> Unit = {},
) {
    Row(
        modifier = modifier.barSurface(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
    ) {
        if (back != null) AppIconButton(ShellIcons.Back, back.contentDescription, back.onClick)
        Text(
            text = title,
            modifier = Modifier.weight(1f).padding(horizontal = GatunoSpacing.sm).semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
            color = MaterialTheme.colorScheme.onBackground,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        actions()
    }
}

@Composable
private fun Modifier.barSurface(): Modifier =
    fillMaxWidth()
        .background(MaterialTheme.colorScheme.background)
        .windowInsetsPadding(WindowInsets.statusBars)
        .height(BarHeight)
        .padding(horizontal = GatunoSpacing.sm)
