package com.gatuno.designsystem.components

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.text.TextLayoutResult
import org.junit.Assert.assertFalse

/** How the one text [text] is laid out, also when the component that holds it clears its semantics. */
internal fun ComposeContentTestRule.layoutOf(text: String): TextLayoutResult =
    onNodeWithText(text, useUnmergedTree = true).textLayout()

private fun SemanticsNodeInteraction.textLayout(): TextLayoutResult {
    val results = mutableListOf<TextLayoutResult>()
    checkNotNull(fetchSemanticsNode().config[SemanticsActions.GetTextLayoutResult].action)(results)
    return results.single()
}

/** Fails when [text] is cut at an edge or ends in an ellipsis. */
internal fun ComposeContentTestRule.assertWhole(text: String) {
    val layout = layoutOf(text)
    assertFalse("$text is cut: ${layout.size}", layout.hasVisualOverflow)
    assertFalse("$text is ellipsised", layout.isLineEllipsized(0))
}
