package com.gatuno.features.reader

import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.unit.em
import com.gatuno.core.ids.LinkTarget

/** [runs] as the text Compose draws, with their styles of [look]; a link calls [open]. */
internal fun annotated(
    runs: List<Run>,
    look: TextLook,
    open: (LinkTarget) -> Unit,
): AnnotatedString =
    buildAnnotatedString {
        var from = 0
        while (from < runs.size) {
            val link = runs[from].link
            var until = from + 1
            while (until < runs.size && runs[until].link == link) until++
            if (link == null) {
                for (index in from until until) append(runs[index], look)
            } else {
                val style = SpanStyle(color = look.accent, textDecoration = TextDecoration.Underline)
                val annotation = LinkAnnotation.Clickable(link.value, TextLinkStyles(style)) { open(link) }
                withLink(annotation) {
                    for (index in from until until) append(runs[index], look)
                }
            }
            from = until
        }
        look.spaceSpacing?.let { room ->
            val text = toAnnotatedString().text
            text.forEachIndexed { index, character ->
                if (character == ' ') addStyle(SpanStyle(letterSpacing = room.em), index, index + 1)
            }
        }
    }

// Marks the markup of the book (strong, code) inside a paragraph, whose style is the reader's.
@Suppress("no-inline-text-style/error")
private fun AnnotatedString.Builder.append(
    run: Run,
    look: TextLook,
) {
    val style =
        SpanStyle(
            fontStyle = if (run.emphasis && look.italics) FontStyle.Italic else null,
            fontWeight = if (run.strong) FontWeight.Bold else null,
            fontFamily = if (run.code) FontFamily.Monospace else null,
            background = if (run.code) look.palette.surface else androidx.compose.ui.graphics.Color.Unspecified,
        )
    val start = length
    append(run.text)
    if (run.emphasis || run.strong || run.code) addStyle(style, start, length)
}
