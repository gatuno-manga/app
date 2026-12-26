package com.gatuno.designsystem.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf

/** The themes a person can pick; [System] follows the OS between Light and Dark. */
enum class ThemeChoice {
    System,
    Light,
    Dark,
    TrueDark,
    Dracula,
    Slate,
}

/** The Gatuno colours of the active theme, for the colours Material has no role for. */
val LocalGatunoColors = staticCompositionLocalOf { DarkGatunoColors }

/** Whether the OS is in dark mode, as [resolveTheme] takes it. */
internal enum class OsMode {
    Light,
    Dark,
}

/** The pair of palettes one [ThemeChoice] stands for. */
internal data class ResolvedTheme(
    val colorScheme: ColorScheme,
    val gatunoColors: GatunoColors,
)

/** Picks the palettes for [choice]; [ThemeChoice.System] gives Light, or Dark when the OS is [OsMode.Dark]. */
internal fun resolveTheme(
    choice: ThemeChoice,
    osMode: OsMode,
): ResolvedTheme =
    when (choice) {
        ThemeChoice.System -> resolveTheme(ThemeChoice.valueOf(osMode.name), osMode)
        ThemeChoice.Light -> ResolvedTheme(LightColorScheme, LightGatunoColors)
        ThemeChoice.Dark -> ResolvedTheme(DarkColorScheme, DarkGatunoColors)
        ThemeChoice.TrueDark -> ResolvedTheme(TrueDarkColorScheme, TrueDarkGatunoColors)
        ThemeChoice.Dracula -> ResolvedTheme(DraculaColorScheme, DraculaGatunoColors)
        ThemeChoice.Slate -> ResolvedTheme(SlateColorScheme, SlateGatunoColors)
    }

/**
 * The Gatuno theme: Material colours and typography from the generated tokens, plus
 * [LocalGatunoColors] for the colours Material has no role for and the palette of the standard
 * reading theme. Icons and texts with no colour of their own are drawn in `onBackground` until a
 * `Surface` or a component sets another.
 */
@Composable
fun GatunoTheme(
    choice: ThemeChoice,
    systemInDarkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    val resolved = resolveTheme(choice, if (systemInDarkTheme) OsMode.Dark else OsMode.Light)
    CompositionLocalProvider(
        LocalGatunoColors provides resolved.gatunoColors,
        LocalStandardReaderPalette provides resolved.standardReaderPalette(),
    ) {
        MaterialTheme(
            colorScheme = resolved.colorScheme,
            typography = GatunoTypography,
        ) {
            // Material answers black outside a Surface, and the shell paints its bars and panes with
            // the background colour alone: without this their icons cannot be seen on a dark theme.
            CompositionLocalProvider(
                LocalContentColor provides MaterialTheme.colorScheme.onBackground,
                content = content,
            )
        }
    }
}

/** The Gatuno colours of the enclosing [GatunoTheme]. */
@Composable
@ReadOnlyComposable
fun gatunoColors(): GatunoColors = LocalGatunoColors.current
