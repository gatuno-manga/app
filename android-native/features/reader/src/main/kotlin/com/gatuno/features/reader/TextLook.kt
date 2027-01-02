package com.gatuno.features.reader

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.gatuno.designsystem.components.molecules.reading.ReadingAlignment
import com.gatuno.designsystem.components.molecules.reading.ReadingFont
import com.gatuno.designsystem.components.molecules.reading.ReadingNumber
import com.gatuno.designsystem.components.molecules.reading.ReadingValues
import com.gatuno.designsystem.theme.GatunoFontFamilies
import com.gatuno.designsystem.theme.GatunoTextStyles
import com.gatuno.designsystem.theme.ReaderPalette

private const val TENTHS = 10f
private const val HUNDREDTHS = 100f

/** The widest the text is when the reader set no line width (`READ-C14`). */
private val WidestColumn = 680.dp

/** How the text of a chapter is drawn: the reader values (#483) and the colours of the reader theme. */
@Immutable
internal data class TextLook(
    val body: TextStyle,
    val title: TextStyle,
    val heading: TextStyle,
    val code: TextStyle,
    val palette: ReaderPalette,
    val italics: Boolean,
    /** The room added to a space, in em: Compose has no word spacing of its own. */
    val spaceSpacing: Float?,
    /**
     * The height of a line of the body in font sizes. The ruler is that many times the size in
     * pixels: a large size in sp does not grow with the system text as a small one does.
     */
    val line: Float,
    val column: Dp,
) {
    val accent: Color get() = palette.accent
}

@Composable
internal fun textLook(
    values: ReadingValues,
    palette: ReaderPalette,
): TextLook {
    val tenths = values.number(ReadingNumber.LineHeight).value ?: DEFAULT_LINE
    val body = bodyStyle(values, palette)
    val words = values.number(ReadingNumber.WordSpacing).value ?: 0
    val letters = values.number(ReadingNumber.LetterSpacing).value ?: 0
    return TextLook(
        body = body,
        title = MaterialTheme.typography.headlineSmall.ofTheReader(values.font, body),
        heading = MaterialTheme.typography.titleLarge.ofTheReader(values.font, body),
        code = codeStyle(body),
        palette = palette,
        italics = !values.italicsSuppressed,
        spaceSpacing = if (words > 0) (letters + words) / HUNDREDTHS else null,
        line = tenths / TENTHS,
        column = columnWidth(values.number(ReadingNumber.LineWidth).value, body),
    )
}

// The text of a book is drawn with the values the reader chose, which no token holds.
@Suppress("no-inline-text-style/error")
private fun bodyStyle(
    values: ReadingValues,
    palette: ReaderPalette,
): TextStyle {
    val size = values.number(ReadingNumber.FontSize).value ?: DEFAULT_SIZE
    val tenths = values.number(ReadingNumber.LineHeight).value ?: DEFAULT_LINE
    val letters = values.number(ReadingNumber.LetterSpacing).value ?: 0
    return GatunoTextStyles.readingSerif.copy(
        color = palette.text,
        fontFamily = values.font.family(),
        fontSize = size.sp,
        lineHeight = (tenths / TENTHS).em,
        letterSpacing = (letters / HUNDREDTHS).em,
        textAlign = values.alignment.align(),
    )
}

/** The mono of the design, which is 16 beside a body of 19, at any size of the body. */
@Suppress("no-inline-text-style/error") // The reader's size.
private fun codeStyle(body: TextStyle): TextStyle =
    GatunoTextStyles.mono.copy(
        color = body.color,
        fontSize = body.fontSize * (GatunoTextStyles.mono.fontSize.value / DEFAULT_SIZE),
        lineHeight = body.lineHeight,
    )

/** With the serif the titles keep the title family of the app; another font draws them too. */
@Suppress("no-inline-text-style/error") // The reader's font.
private fun TextStyle.ofTheReader(
    font: ReadingFont,
    body: TextStyle,
): TextStyle =
    copy(
        color = body.color,
        fontFamily = if (font == ReadingFont.Serif) fontFamily else body.fontFamily,
        letterSpacing = body.letterSpacing,
        textAlign = body.textAlign,
    )

/** [characters] zeros of the body, which is what a `ch` is on the website; with none, 680 dp. */
@Composable
private fun columnWidth(
    characters: Int?,
    body: TextStyle,
): Dp {
    val measurer = rememberTextMeasurer()
    if (characters == null) return WidestColumn
    val zero = measurer.measure("0", body.copy(letterSpacing = 0.em)).size.width
    return with(LocalDensity.current) { (zero * characters).toDp() }
}

private fun ReadingFont.family(): FontFamily =
    when (this) {
        ReadingFont.Serif -> GatunoFontFamilies.Literata
        ReadingFont.Sans -> GatunoFontFamilies.Manrope
        ReadingFont.Lexend -> GatunoFontFamilies.Lexend
        ReadingFont.Atkinson -> GatunoFontFamilies.AtkinsonHyperlegible
        ReadingFont.OpenDyslexic -> GatunoFontFamilies.OpenDyslexic
    }

private fun ReadingAlignment.align(): TextAlign =
    when (this) {
        ReadingAlignment.Left -> TextAlign.Left
        ReadingAlignment.Center -> TextAlign.Center
        ReadingAlignment.Justify -> TextAlign.Justify
    }

private const val DEFAULT_SIZE = 19
private const val DEFAULT_LINE = 18
