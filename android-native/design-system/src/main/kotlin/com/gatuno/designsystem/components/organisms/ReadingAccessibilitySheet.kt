package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.ItalicIcon
import com.gatuno.designsystem.components.LayersIcon
import com.gatuno.designsystem.components.molecules.AppSwitchRow
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.designsystem.components.molecules.SettingTile
import com.gatuno.designsystem.components.molecules.reading.DyslexiaPresetCard
import com.gatuno.designsystem.components.molecules.reading.ReadingAlignmentRow
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.components.molecules.reading.ReadingFontRow
import com.gatuno.designsystem.components.molecules.reading.ReadingNumber
import com.gatuno.designsystem.components.molecules.reading.ReadingThemePicker
import com.gatuno.designsystem.components.molecules.reading.ReadingValues
import com.gatuno.designsystem.theme.GatunoSpacing

/**
 * The accessibility values of the text reader (`READ-C19` to `READ-C21`), in a bottom sheet: the
 * dyslexia preset, the theme, and a row for each other value. It covers the page, so what goes wrong
 * is said in [notices], inside the sheet.
 */
@Composable
fun ReadingAccessibilitySheet(
    values: ReadingValues,
    notices: SnackbarHostState,
    onChange: (ReadingChange) -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    ReadingSheet(stringResource(R.string.reading_accessibility_title), notices, onClose, modifier) {
        Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
            DyslexiaPresetCard(values, { onChange(ReadingChange.DyslexiaPreset(it)) })
            ReadingThemePicker(values.theme, { onChange(ReadingChange.Theme(it)) })
            Rows(values, onChange)
        }
    }
}

@Composable
private fun Rows(
    values: ReadingValues,
    onChange: (ReadingChange) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier) {
        ReadingFontRow(values.font, { onChange(ReadingChange.Font(it)) })
        Stepper(ReadingNumber.LetterSpacing, values, onChange)
        Stepper(ReadingNumber.WordSpacing, values, onChange)
        Stepper(ReadingNumber.LineWidth, values, onChange)
        ReadingAlignmentRow(values.alignment, { onChange(ReadingChange.Alignment(it)) })
        AppSwitchRow(italicsText(), values.italicsSuppressed, { onChange(ReadingChange.SuppressItalics(it)) }) {
            SettingTile(ItalicIcon)
        }
        AppSwitchRow(rulerText(), values.rulerOn, { onChange(ReadingChange.Ruler(it)) }) {
            SettingTile(LayersIcon)
        }
    }
}

@Composable
private fun italicsText() =
    ListItemText(
        stringResource(R.string.reading_suppress_italics),
        stringResource(R.string.reading_suppress_italics_desc),
    )

@Composable
private fun rulerText() =
    ListItemText(stringResource(R.string.reading_ruler_title), stringResource(R.string.reading_ruler_desc))
