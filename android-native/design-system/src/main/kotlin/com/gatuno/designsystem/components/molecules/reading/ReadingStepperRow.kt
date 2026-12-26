package com.gatuno.designsystem.components.molecules.reading

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.offset
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.AlignJustifyIcon
import com.gatuno.designsystem.components.HashIcon
import com.gatuno.designsystem.components.MinusIcon
import com.gatuno.designsystem.components.MoveHorizontalIcon
import com.gatuno.designsystem.components.PlusIcon
import com.gatuno.designsystem.components.TypeIcon
import com.gatuno.designsystem.components.WrapTextIcon
import com.gatuno.designsystem.components.atoms.AppTileButton
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.designsystem.components.molecules.RowTitle
import com.gatuno.designsystem.components.molecules.SettingRow
import com.gatuno.designsystem.components.molecules.SettingTile

private const val TENTHS = 10.0

/** What a step button keeps free around its tile: the last tile ends where the other controls end. */
private val TileInset = 8.dp

/**
 * A number of the reader and the two buttons that move it by one step. The title holds the value and
 * is a live region (`READ-A3`), so a screen reader says each new one after a tap.
 */
@Composable
fun ReadingStepperRow(
    number: ReadingNumber,
    stepped: SteppedValue,
    onStep: (ReadingStep) -> Unit,
    modifier: Modifier = Modifier,
) {
    val texts = number.texts
    SettingRow(
        text = ListItemText(titleOf(number, stepped.value), stringResource(texts.description)),
        tile = { SettingTile(texts.icon) },
        modifier = modifier,
        title = RowTitle.Live,
    ) {
        val decrease = { onStep(ReadingStep.Decrease) }.takeIf { stepped.place != StepPlace.AtLower }
        val increase = { onStep(ReadingStep.Increase) }.takeIf { stepped.place != StepPlace.AtUpper }
        Row(Modifier.offset(x = TileInset)) {
            AppTileButton(MinusIcon, stringResource(texts.decrease), decrease)
            AppTileButton(PlusIcon, stringResource(texts.increase), increase)
        }
    }
}

@Composable
private fun titleOf(
    number: ReadingNumber,
    value: Int?,
): String =
    when {
        value == null -> stringResource(R.string.reading_line_width_off)
        number == ReadingNumber.LineHeight -> stringResource(R.string.reading_line_height, tenths(value))
        else -> stringResource(number.texts.title, value)
    }

/** 18 as "1.8", with the decimal mark of the language of the app. */
@Composable
internal fun tenths(value: Int): String = "%.1f".format(LocalConfiguration.current.locales[0], value / TENTHS)

private data class StepperTexts(
    val icon: ImageVector,
    @param:StringRes val title: Int,
    @param:StringRes val description: Int,
    @param:StringRes val decrease: Int,
    @param:StringRes val increase: Int,
)

private val ReadingNumber.texts: StepperTexts
    get() =
        when (this) {
            ReadingNumber.FontSize ->
                StepperTexts(
                    TypeIcon,
                    R.string.reading_font_size,
                    R.string.reading_font_size_desc,
                    R.string.reading_decrease_font_size,
                    R.string.reading_increase_font_size,
                )
            ReadingNumber.LineHeight ->
                StepperTexts(
                    AlignJustifyIcon,
                    R.string.reading_line_height,
                    R.string.reading_line_height_desc,
                    R.string.reading_decrease_line_height,
                    R.string.reading_increase_line_height,
                )
            ReadingNumber.LetterSpacing ->
                StepperTexts(
                    MoveHorizontalIcon,
                    R.string.reading_letter_spacing,
                    R.string.reading_letter_spacing_desc,
                    R.string.reading_decrease_letter_spacing,
                    R.string.reading_increase_letter_spacing,
                )
            ReadingNumber.WordSpacing ->
                StepperTexts(
                    HashIcon,
                    R.string.reading_word_spacing,
                    R.string.reading_word_spacing_desc,
                    R.string.reading_decrease_word_spacing,
                    R.string.reading_increase_word_spacing,
                )
            ReadingNumber.LineWidth ->
                StepperTexts(
                    WrapTextIcon,
                    R.string.reading_line_width,
                    R.string.reading_line_width_desc,
                    R.string.reading_decrease_line_width,
                    R.string.reading_increase_line_width,
                )
        }
