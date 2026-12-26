package com.gatuno.designsystem.components.molecules.reading

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.molecules.SwatchGrid
import com.gatuno.designsystem.components.molecules.SwatchLabels
import com.gatuno.designsystem.components.molecules.SwatchLayout
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.GatunoTextStyles
import com.gatuno.designsystem.theme.ReaderPalettes

private const val SAMPLE = "Aa"
private val SwatchMaxWidth = 84.dp
private val SampleHeight = 56.dp
private val DotSize = 4.dp
private val PartsGap = 6.dp
private val SelectedBorder = 2.dp

/** `Core/Atom/Leitor/Tema de leitura`: the themes of the reader, one radio group with its name. */
@Composable
fun ReadingThemePicker(
    current: ReadingTheme,
    onChoose: (ReadingTheme) -> Unit,
    modifier: Modifier = Modifier,
) {
    val themes = ReadingTheme.entries
    SwatchGrid(
        name = stringResource(R.string.reading_theme_title),
        texts = SwatchLabels(themes.map { stringResource(it.label) }, MaterialTheme.typography.labelSmall),
        layout = SwatchLayout(themes.size, GatunoSpacing.xs, SwatchMaxWidth),
        modifier = modifier,
    ) { place, size ->
        val theme = themes[place]
        Swatch(theme, chosen = theme == current, { onChoose(theme) }, size)
    }
}

@get:StringRes
internal val ReadingTheme.label: Int
    get() =
        when (this) {
            ReadingTheme.Standard -> R.string.reading_theme_standard
            ReadingTheme.Sepia -> R.string.reading_theme_sepia
            ReadingTheme.Cream -> R.string.reading_theme_cream
            ReadingTheme.HighContrast -> R.string.reading_theme_high_contrast
        }

@Composable
private fun Swatch(
    theme: ReadingTheme,
    chosen: Boolean,
    onChoose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier =
            modifier
                .clip(RoundedCornerShape(GatunoRadius.md))
                .selectable(chosen, role = Role.RadioButton, onClick = onChoose),
        verticalArrangement = Arrangement.spacedBy(PartsGap),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Sample(coloursOf(theme), chosen)
        Text(
            text = stringResource(theme.label),
            modifier = Modifier.fillMaxWidth(),
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.labelSmall,
        )
        val dot = if (chosen) MaterialTheme.colorScheme.primary else Color.Transparent
        Box(Modifier.size(DotSize).background(dot, RoundedCornerShape(GatunoRadius.pill)))
    }
}

private class SampleColours(
    val background: Color,
    val text: Color,
    val border: Color,
)

/** The standard theme takes the colours of the app (`READ-C17`), the others their own. */
@Composable
private fun coloursOf(theme: ReadingTheme): SampleColours {
    val palette =
        when (theme) {
            ReadingTheme.Standard -> {
                val app = MaterialTheme.colorScheme
                return SampleColours(app.background, app.onSurface, app.outline)
            }
            ReadingTheme.Sepia -> ReaderPalettes.Sepia
            ReadingTheme.Cream -> ReaderPalettes.Creme
            ReadingTheme.HighContrast -> ReaderPalettes.AltoContraste
        }
    return SampleColours(palette.background, palette.text, palette.border)
}

@Composable
private fun Sample(
    colours: SampleColours,
    chosen: Boolean,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(GatunoRadius.md)
    val width = if (chosen) SelectedBorder else 1.dp
    val border = if (chosen) MaterialTheme.colorScheme.primary else colours.border
    Box(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = SampleHeight)
                .background(colours.background, shape)
                .border(width, border, shape),
        contentAlignment = Alignment.Center,
    ) {
        Text(SAMPLE, Modifier.clearAndSetSemantics {}, colours.text, style = GatunoTextStyles.readingDyslexia)
    }
}
