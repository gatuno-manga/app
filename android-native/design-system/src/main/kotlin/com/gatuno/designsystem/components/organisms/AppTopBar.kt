package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.autoSizeDownToUnscaled
import com.gatuno.designsystem.theme.GatunoSpacing

/** The height of the frames; the bar grows over it when a large font scale makes the title taller. */
private val BarMinHeight = 64.dp
private val LogoSize = 32.dp

/** The back action of a top bar: what a screen reader says, and what a tap does. */
data class BackAction(
    val contentDescription: String,
    val onClick: () -> Unit,
)

/**
 * The top bar of a screen: a [title], an optional [back] action and a slot for [actions] on the
 * right. It takes the status bar inset, so a screen draws it first and edge to edge. A null [title]
 * draws none, for a screen whose content has its own heading.
 */
@Composable
fun AppTopBar(
    title: String?,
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
        if (title == null) Spacer(Modifier.weight(1f)) else BarTitle(title, Modifier.weight(1f))
        actions()
    }
}

/**
 * One line when the title fits, else two of about the same length. A title that is longer still, or
 * has a word wider than its room, as at a large font scale, is drawn smaller, never below its size at
 * font scale 1.0 (#908).
 */
@Composable
private fun BarTitle(
    title: String,
    modifier: Modifier = Modifier,
) {
    val style = MaterialTheme.typography.titleLarge.copy(lineBreak = LineBreak.Heading)
    Text(
        text = title,
        modifier = modifier.padding(horizontal = GatunoSpacing.sm).semantics { heading() },
        style = style,
        color = MaterialTheme.colorScheme.onBackground,
        autoSize = autoSizeDownToUnscaled(style),
        maxLines = 2,
        overflow = TextOverflow.Ellipsis,
    )
}

/**
 * The top bar of the home, the one tab root that shows the logo instead of a title (`HOME-C1`):
 * the logo at the start and a slot for [actions] on the right. The logo is the heading of the
 * screen, named "Gatuno".
 */
@Composable
fun AppLogoBar(
    modifier: Modifier = Modifier,
    actions: @Composable RowScope.() -> Unit = {},
) {
    val name = stringResource(R.string.common_logo_label)
    Row(modifier = modifier.barSurface(), verticalAlignment = Alignment.CenterVertically) {
        Image(
            painter = painterResource(R.drawable.gatuno_logo),
            contentDescription = name,
            modifier = Modifier.padding(start = GatunoSpacing.sm).size(LogoSize).semantics { heading() },
        )
        Spacer(Modifier.weight(1f))
        actions()
    }
}

@Composable
private fun Modifier.barSurface(): Modifier =
    fillMaxWidth()
        .background(MaterialTheme.colorScheme.background)
        .windowInsetsPadding(WindowInsets.statusBars)
        .heightIn(min = BarMinHeight)
        .padding(horizontal = GatunoSpacing.sm)
