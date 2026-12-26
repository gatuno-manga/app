package com.gatuno.features.settings.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import com.gatuno.core.ffi.AppTheme
import com.gatuno.designsystem.components.molecules.ThemePicker
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.features.settings.R
import com.gatuno.features.settings.components.molecules.nameOf

/** The six themes under their caption, and what the system one does (`SET-C1`, `SET-G2`). */
@Composable
internal fun ThemeSection(
    current: AppTheme,
    onChoose: (AppTheme) -> Unit,
    modifier: Modifier = Modifier,
) {
    val name = stringResource(R.string.settings_settings_theme_title)
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md)) {
        // The group of the swatches has this name, so a screen reader does not stop here (`SET-A2`).
        Text(name, Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleMedium)
        ThemePicker(name, { stringResource(nameOf(it.stored())) }, current.choice, { onChoose(it.stored()) })
        Text(
            text = stringResource(R.string.settings_theme_note),
            color = LocalGatunoColors.current.textSecondary,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

private val AppTheme.choice: ThemeChoice
    get() =
        when (this) {
            AppTheme.SYSTEM -> ThemeChoice.System
            AppTheme.LIGHT -> ThemeChoice.Light
            AppTheme.DARK -> ThemeChoice.Dark
            AppTheme.TRUE_DARK -> ThemeChoice.TrueDark
            AppTheme.DRACULA -> ThemeChoice.Dracula
            AppTheme.SLATE -> ThemeChoice.Slate
        }

private fun ThemeChoice.stored(): AppTheme = AppTheme.entries.first { it.choice == this }
