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
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.vector.ImageVector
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
import com.gatuno.designsystem.theme.HeroColors

/** The height of the frames; the bar grows over it when a large font scale makes the title taller. */
private val BarMinHeight = 64.dp
private val LogoSize = 32.dp

/**
 * The back action of a top bar: what a screen reader says, and what a tap does. [icon] is another one
 * for a bar that is left as a whole, such as the bar of a selection.
 */
data class BackAction(
    val contentDescription: String,
    val icon: ImageVector,
    val onClick: () -> Unit,
) {
    /** The arrow of a back action. */
    constructor(contentDescription: String, onClick: () -> Unit) : this(contentDescription, ShellIcons.Back, onClick)
}

/** What a top bar is drawn on. */
enum class TopBarGround {
    /** Its own: the colour of the page. */
    Page,

    /** What is behind it, which is of the colour of the page. */
    Clear,

    /**
     * What is behind it, a picture: a scrim and light icons, which can be told from any picture. The
     * screen asks for the icons of the status bar with [HeroColors.scrim].
     */
    Picture,
}

/**
 * The top bar of a screen: a [title], an optional [back] action and a slot for [actions] on the
 * right. It takes the status bar inset, so a screen draws it first and edge to edge. A null [title]
 * draws none, for a screen whose content has its own heading. A screen whose content goes under the bar
 * says with [ground] what is behind it.
 */
@Composable
fun AppTopBar(
    title: String?,
    modifier: Modifier = Modifier,
    back: BackAction? = null,
    ground: TopBarGround = TopBarGround.Page,
    actions: @Composable RowScope.() -> Unit = {},
) {
    val ink = if (ground == TopBarGround.Picture) HeroColors.ink else MaterialTheme.colorScheme.onBackground
    Row(
        modifier = modifier.barSurface(ground),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
    ) {
        CompositionLocalProvider(LocalContentColor provides ink) {
            if (back != null) AppIconButton(back.icon, back.contentDescription, back.onClick)
            if (title == null) Spacer(Modifier.weight(1f)) else BarTitle(title, Modifier.weight(1f))
            actions()
        }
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
private fun Modifier.barSurface(ground: TopBarGround = TopBarGround.Page): Modifier =
    fillMaxWidth()
        .then(groundModifier(ground))
        .windowInsetsPadding(WindowInsets.statusBars)
        .heightIn(min = BarMinHeight)
        .padding(horizontal = GatunoSpacing.sm)

/** The scrim reaches under the bar by half its height, so that it ends in no edge. */
private const val SCRIM_REACH = 1.5f

/** The scrim is whole down to here, which is behind the icons. */
private const val SCRIM_WHOLE = 0.52f

@Composable
private fun groundModifier(ground: TopBarGround): Modifier =
    when (ground) {
        TopBarGround.Page -> Modifier.background(MaterialTheme.colorScheme.background)
        TopBarGround.Clear -> Modifier
        TopBarGround.Picture -> Modifier.drawBehind { drawScrim() }
    }

private fun DrawScope.drawScrim() {
    val scrim = size.copy(height = size.height * SCRIM_REACH)
    val fade =
        Brush.verticalGradient(
            0f to HeroColors.scrim,
            SCRIM_WHOLE to HeroColors.scrim,
            1f to Color.Transparent,
            endY = scrim.height,
        )
    drawRect(fade, size = scrim)
}
