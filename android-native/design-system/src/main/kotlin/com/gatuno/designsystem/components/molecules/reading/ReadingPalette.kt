package com.gatuno.designsystem.components.molecules.reading

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import com.gatuno.designsystem.theme.LocalStandardReaderPalette
import com.gatuno.designsystem.theme.ReaderPalette
import com.gatuno.designsystem.theme.ReaderPalettes

/**
 * The colours of [theme], the one source of the swatches and the reader: the standard theme has
 * those of the app theme (`READ-C17`), the others their own.
 */
@Composable
@ReadOnlyComposable
fun readingPalette(theme: ReadingTheme): ReaderPalette =
    when (theme) {
        ReadingTheme.Standard -> LocalStandardReaderPalette.current
        ReadingTheme.Sepia -> ReaderPalettes.Sepia
        ReadingTheme.Cream -> ReaderPalettes.Creme
        ReadingTheme.HighContrast -> ReaderPalettes.AltoContraste
    }
