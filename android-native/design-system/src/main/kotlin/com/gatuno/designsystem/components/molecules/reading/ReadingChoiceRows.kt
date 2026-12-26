package com.gatuno.designsystem.components.molecules.reading

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.AlignLeftIcon
import com.gatuno.designsystem.components.TypeIcon
import com.gatuno.designsystem.components.atoms.AppSelect
import com.gatuno.designsystem.components.atoms.SelectOptions
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.designsystem.components.molecules.SettingRow
import com.gatuno.designsystem.components.molecules.SettingTile

/** The font of the text reader, chosen from a menu. */
@Composable
fun ReadingFontRow(
    current: ReadingFont,
    onChoose: (ReadingFont) -> Unit,
    modifier: Modifier = Modifier,
) {
    val title = stringResource(R.string.reading_font_family)
    val labels = ReadingFont.entries.map { stringResource(it.label) }
    SettingRow(
        text = ListItemText(title, stringResource(R.string.reading_font_family_desc)),
        tile = { SettingTile(TypeIcon) },
        modifier = modifier,
    ) {
        AppSelect(title, SelectOptions(labels, current.ordinal), { onChoose(ReadingFont.entries[it]) })
    }
}

@get:StringRes
internal val ReadingFont.label: Int
    get() =
        when (this) {
            ReadingFont.Serif -> R.string.reading_font_serif
            ReadingFont.Sans -> R.string.reading_font_sans
            ReadingFont.Lexend -> R.string.reading_font_lexend
            ReadingFont.Atkinson -> R.string.reading_font_atkinson
            ReadingFont.OpenDyslexic -> R.string.reading_font_open_dyslexic
        }

/** The alignment of the text reader, chosen from a menu. */
@Composable
fun ReadingAlignmentRow(
    current: ReadingAlignment,
    onChoose: (ReadingAlignment) -> Unit,
    modifier: Modifier = Modifier,
) {
    val title = stringResource(R.string.reading_alignment)
    val labels = ReadingAlignment.entries.map { stringResource(it.label) }
    SettingRow(
        text = ListItemText(title, stringResource(R.string.reading_alignment_desc)),
        tile = { SettingTile(AlignLeftIcon) },
        modifier = modifier,
    ) {
        AppSelect(title, SelectOptions(labels, current.ordinal), { onChoose(ReadingAlignment.entries[it]) })
    }
}

@get:StringRes
internal val ReadingAlignment.label: Int
    get() =
        when (this) {
            ReadingAlignment.Left -> R.string.reading_align_left
            ReadingAlignment.Center -> R.string.reading_align_center
            ReadingAlignment.Justify -> R.string.reading_align_justify
        }
