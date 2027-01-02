package com.gatuno.designsystem.components.molecules.reading

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.atoms.SummaryChip
import com.gatuno.designsystem.components.molecules.AppSwitchRow
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.designsystem.theme.GatunoFontFamilies
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private const val SAMPLE = "Aa"
private val TileSize = 40.dp
private val ChipGap = 6.dp

/**
 * The dyslexia preset (`READ-C21`): its switch, and a chip for each value it controls. The chips show
 * the values in use, so they follow a later change of one of them.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DyslexiaPresetCard(
    values: ReadingValues,
    onChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalGatunoColors.current
    val shape = RoundedCornerShape(GatunoRadius.lg)
    Column(
        modifier
            .fillMaxWidth()
            .background(colors.primary10, shape)
            .border(1.dp, colors.primary15, shape)
            .padding(horizontal = GatunoSpacing.lg)
            .padding(top = GatunoSpacing.xs, bottom = GatunoSpacing.lg),
    ) {
        val text =
            ListItemText(
                stringResource(R.string.reading_dyslexia_title),
                stringResource(R.string.reading_dyslexia_desc),
            )
        AppSwitchRow(text, values.dyslexiaPresetOn, onChange) { SampleTile() }
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(ChipGap),
            verticalArrangement = Arrangement.spacedBy(ChipGap),
        ) {
            chipsOf(values).forEach { SummaryChip(it) }
        }
    }
}

// A sample of the font the preset turns on, so the font is its content.
@Suppress("no-inline-text-style/error")
@Composable
private fun SampleTile(modifier: Modifier = Modifier) {
    val scheme = MaterialTheme.colorScheme
    Box(
        modifier
            .size(TileSize)
            .background(scheme.primary, RoundedCornerShape(GatunoRadius.md))
            .clearAndSetSemantics {},
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = SAMPLE,
            color = scheme.onPrimary,
            softWrap = false,
            style = MaterialTheme.typography.titleSmall.copy(fontFamily = GatunoFontFamilies.Lexend),
        )
    }
}

@Composable
private fun chipsOf(values: ReadingValues): List<String> =
    listOfNotNull(
        stringResource(R.string.reading_chip_font, stringResource(values.font.label)),
        stringResource(R.string.reading_chip_alignment, stringResource(values.alignment.label)),
        spacingChip(R.string.reading_chip_letters, values.number(ReadingNumber.LetterSpacing)),
        spacingChip(R.string.reading_chip_words, values.number(ReadingNumber.WordSpacing)),
        values.number(ReadingNumber.LineHeight).value?.let { stringResource(R.string.reading_chip_line, tenths(it)) },
        values.number(ReadingNumber.LineWidth).value?.let { stringResource(R.string.reading_chip_width, it) },
        stringResource(R.string.reading_chip_background, stringResource(values.theme.label)),
        if (values.italicsSuppressed) stringResource(R.string.reading_chip_no_italics) else null,
        if (values.rulerOn) stringResource(R.string.reading_chip_ruler) else null,
    )

/** Nothing for no extra space. */
@Composable
private fun spacingChip(
    text: Int,
    spacing: SteppedValue,
): String? = spacing.value?.takeIf { it > 0 }?.let { stringResource(text, it.toString()) }
