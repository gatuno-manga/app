package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.CheckIcon
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.OsMode
import com.gatuno.designsystem.theme.ResolvedTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.designsystem.theme.resolveTheme

private const val COLUMNS = 3
private val PreviewHeight = 72.dp
private val SelectedBorder = 2.dp
private val DiscSize = 20.dp
private val DiscIconSize = 12.dp
private val LineHeight = 6.dp
private val ShortLineWidth = 24.dp
private val PillHeight = 10.dp
private val PillWidth = 16.dp

/**
 * The themes of the app as a grid of swatches (`SET-C1`, `SET-A1`), one radio group named [name]. The
 * chosen one has an outline and a check, so it is not told by colour alone. [onChoose] is called for
 * every tap, also on [current]: an earlier choice can still be on its way to be stored.
 */
@Composable
fun ThemePicker(
    name: String,
    nameOf: @Composable (ThemeChoice) -> String,
    current: ThemeChoice,
    onChoose: (ThemeChoice) -> Unit,
    modifier: Modifier = Modifier,
) {
    val themes = ThemeChoice.entries
    val names = themes.map { nameOf(it) }
    SwatchGrid(
        name = name,
        texts = SwatchLabels(names, MaterialTheme.typography.labelMedium),
        layout = SwatchLayout(COLUMNS, GatunoSpacing.md),
        modifier = modifier,
    ) { place, size ->
        val theme = themes[place]
        Column(
            modifier =
                size
                    .clip(RoundedCornerShape(GatunoRadius.md))
                    .selectable(theme == current, role = Role.RadioButton, onClick = { onChoose(theme) }),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        ) {
            Preview(theme, chosen = theme == current)
            SwatchName(names[place])
        }
    }
}

@Composable
private fun SwatchName(
    name: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = name,
        modifier = modifier.fillMaxWidth(),
        textAlign = TextAlign.Center,
        style = MaterialTheme.typography.labelMedium,
    )
}

/** The theme in its own colours, whatever the theme of the app is; the system one is half Light and half Dark. */
@Composable
private fun Preview(
    choice: ThemeChoice,
    chosen: Boolean,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(GatunoRadius.md)
    val scheme = MaterialTheme.colorScheme
    val outline =
        if (chosen) {
            Modifier.border(
                SelectedBorder,
                scheme.primary,
                shape,
            )
        } else {
            Modifier.border(1.dp, scheme.outline, shape)
        }
    val shown = if (choice == ThemeChoice.System) listOf(ThemeChoice.Light, ThemeChoice.Dark) else listOf(choice)
    Box(modifier.fillMaxWidth().height(PreviewHeight).clip(shape)) {
        Row { shown.forEach { Sample(resolveTheme(it, OsMode.Light), Modifier.weight(1f)) } }
        // Drawn over the sample, which would hide the outline.
        Box(Modifier.matchParentSize().then(outline))
        if (chosen) ChosenDisc(Modifier.align(Alignment.TopEnd).padding(GatunoSpacing.xs))
    }
}

@Composable
private fun ChosenDisc(modifier: Modifier = Modifier) {
    val scheme = MaterialTheme.colorScheme
    Box(
        modifier.size(DiscSize).background(scheme.primary, RoundedCornerShape(GatunoRadius.pill)),
        contentAlignment = Alignment.Center,
    ) {
        Icon(CheckIcon, contentDescription = null, Modifier.size(DiscIconSize), scheme.onPrimary)
    }
}

/** A few lines of text and a button, in the colours of [theme]. */
@Composable
private fun Sample(
    theme: ResolvedTheme,
    modifier: Modifier = Modifier,
) {
    val scheme = theme.colorScheme
    val pill = RoundedCornerShape(GatunoRadius.pill)
    Column(
        modifier.fillMaxHeight().background(scheme.background).padding(horizontal = GatunoSpacing.md),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm, Alignment.CenterVertically),
    ) {
        Line(scheme.onSurface, Modifier.width(ShortLineWidth))
        Line(theme.gatunoColors.textSecondary, Modifier.fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
            Box(Modifier.size(PillWidth, PillHeight).background(scheme.primary, pill))
            Box(
                Modifier
                    .weight(1f)
                    .height(PillHeight)
                    .background(scheme.surfaceContainerHighest, pill)
                    .border(1.dp, scheme.outline, pill),
            )
        }
    }
}

@Composable
private fun Line(
    color: Color,
    modifier: Modifier = Modifier,
) {
    Box(modifier.height(LineHeight).background(color, RoundedCornerShape(GatunoRadius.pill)))
}
