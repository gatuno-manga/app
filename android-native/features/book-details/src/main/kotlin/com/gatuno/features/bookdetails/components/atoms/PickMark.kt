package com.gatuno.features.bookdetails.components.atoms

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Checkbox
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp

private val MarkSize = 24.dp

/** The box of a chapter that can be picked, drawn: the row is the checkbox that a screen reader hears. */
@Composable
internal fun PickMark(
    picked: Boolean,
    modifier: Modifier = Modifier,
) {
    Box(modifier.size(MarkSize).clearAndSetSemantics {}, contentAlignment = Alignment.Center) {
        Checkbox(checked = picked, onCheckedChange = null)
    }
}
