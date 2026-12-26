package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.LucideEyeIcon
import com.gatuno.designsystem.components.molecules.AppListItem
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.designsystem.components.molecules.reading.ReadingAlignmentRow
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.components.molecules.reading.ReadingFontRow
import com.gatuno.designsystem.components.molecules.reading.ReadingNumber
import com.gatuno.designsystem.components.molecules.reading.ReadingStepperRow
import com.gatuno.designsystem.components.molecules.reading.ReadingThemePicker
import com.gatuno.designsystem.components.molecules.reading.ReadingValues
import com.gatuno.designsystem.theme.GatunoSpacing

/**
 * The reading theme, the values of the text reader and the way to the accessibility sheet
 * (`SET-C4`, `READ-C15`), on the Reading page of the settings and in the sheet of the reader. It
 * shows [values] and keeps no copy; [onChange] is what a tap asks for.
 */
@Composable
fun ReadingControls(
    values: ReadingValues,
    onChange: (ReadingChange) -> Unit,
    onOpenAccessibility: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l)) {
        Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md)) {
            Caption(stringResource(R.string.reading_theme_title))
            ReadingThemePicker(values.theme, { onChange(ReadingChange.Theme(it)) })
        }
        Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
            Caption(stringResource(R.string.reading_text_title))
            ReadingFontRow(values.font, { onChange(ReadingChange.Font(it)) })
            Stepper(ReadingNumber.FontSize, values, onChange)
            Stepper(ReadingNumber.LineHeight, values, onChange)
            ReadingAlignmentRow(values.alignment, { onChange(ReadingChange.Alignment(it)) })
            AppListItem(LucideEyeIcon, accessibilityText(), onOpenAccessibility)
        }
    }
}

@Composable
internal fun Stepper(
    number: ReadingNumber,
    values: ReadingValues,
    onChange: (ReadingChange) -> Unit,
    modifier: Modifier = Modifier,
) = ReadingStepperRow(number, values.number(number), { onChange(ReadingChange.Step(number, it)) }, modifier)

@Composable
private fun accessibilityText() =
    ListItemText(
        stringResource(R.string.reading_accessibility_row),
        stringResource(R.string.reading_accessibility_row_desc),
    )

/** It is only seen: the group and the rows under it carry their own names (`SET-A2`). */
@Composable
private fun Caption(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(text, modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleMedium)
}
