package com.gatuno.designsystem.theme

import androidx.compose.runtime.staticCompositionLocalOf

/** Alpha of `leitura/destaque`, the same in the fixed palettes for paper. */
private const val HIGHLIGHT_ALPHA = 0x1F / 255f

/**
 * The soft text is the text at 70%, the lowest alpha that keeps 4.5:1 on the surface of every app
 * theme: `color/text-secondary` fails on Light, True-dark and Dracula.
 */
private const val SOFT_TEXT_ALPHA = 0xB3 / 255f

/**
 * The palette of the reading theme "Padrão", made of the tokens of an app theme (`READ-C17`). The
 * generated `ReaderPalettes.Padrao` is the Figma mode, which has the colours of Dark only.
 */
internal fun ResolvedTheme.standardReaderPalette(): ReaderPalette =
    ReaderPalette(
        accent = colorScheme.primary,
        onAccent = colorScheme.onPrimary,
        border = colorScheme.outline,
        highlight = colorScheme.primary.copy(alpha = HIGHLIGHT_ALPHA),
        background = colorScheme.background,
        surface = colorScheme.surfaceContainerHighest,
        text = colorScheme.onSurface,
        textSoft = colorScheme.onSurface.copy(alpha = SOFT_TEXT_ALPHA),
    )

/**
 * The standard palette of the enclosing [GatunoTheme]. It is apart from the Material colours because
 * the reader replaces those with its own theme, and "Padrão" is the app theme in there too.
 */
internal val LocalStandardReaderPalette =
    staticCompositionLocalOf { ResolvedTheme(DarkColorScheme, DarkGatunoColors).standardReaderPalette() }
