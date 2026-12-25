package com.gatuno.testing

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.text.TextLayoutResult
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue

/** How the one text [text] is laid out, also when the component that holds it clears its semantics. */
fun ComposeContentTestRule.layoutOf(text: String): TextLayoutResult =
    onNodeWithText(text, useUnmergedTree = true).textLayout()

private fun SemanticsNodeInteraction.textLayout(): TextLayoutResult {
    val results = mutableListOf<TextLayoutResult>()
    checkNotNull(fetchSemanticsNode().config[SemanticsActions.GetTextLayoutResult].action)(results)
    return results.single()
}

/** Fails when [text] is cut at an edge, ends in an ellipsis or has a word broken over two lines. */
fun ComposeContentTestRule.assertWhole(text: String) {
    val layout = layoutOf(text)
    // Not hasVisualOverflow: a text whose size is rounded down to a pixel has it too.
    val drawn = layout.multiParagraph
    val cut = drawn.didExceedMaxLines || layout.size.height + 1 < drawn.height
    assertFalse("$text is cut: ${layout.size}", cut)
    repeat(layout.lineCount) { line ->
        assertFalse("$text is ellipsised", layout.isLineEllipsized(line))
        assertTrue("$text is cut: ${layout.size}", layout.getLineRight(line) <= layout.size.width + 1)
        val end = layout.getLineEnd(line)
        val between = end == text.length || text[end - 1].isWhitespace() || text[end - 1] == '-'
        assertTrue("$text has a broken word at $end", between)
    }
}
