package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val FocusRingWidth = 2.dp

/** The label a screen reader says for a book: the [title], then the kind when there is one. */
@Composable
internal fun bookLabel(book: BookSummary): String =
    book.kind?.let { stringResource(R.string.book_card_label, book.title, stringResource(it.label)) } ?: book.title

/**
 * Makes a book molecule one button: it is [label], it has the button role and a click action, and
 * what it holds (the cover, the badge, the texts) is not an item of its own. [interaction] feeds
 * the pressed and the focused look of [InteractionOverlay].
 */
internal fun Modifier.bookButton(
    label: String,
    interaction: MutableInteractionSource,
    onClick: () -> Unit,
): Modifier =
    clickable(interactionSource = interaction, indication = null, role = Role.Button, onClick = onClick)
        .clearAndSetSemantics { contentDescription = label }

/**
 * What the pressed and the focused state of a book molecule look like, drawn over the area it
 * fills: the `color/hover` tint while [interaction] is pressed, and a 2 dp `color/primary` ring
 * while it has focus.
 */
@Composable
internal fun InteractionOverlay(
    interaction: MutableInteractionSource,
    shape: RoundedCornerShape,
    modifier: Modifier = Modifier,
) {
    val pressed by interaction.collectIsPressedAsState()
    val focused by interaction.collectIsFocusedAsState()
    var look = modifier
    if (pressed) look = look.background(LocalGatunoColors.current.hover, shape)
    if (focused) look = look.border(BorderStroke(FocusRingWidth, MaterialTheme.colorScheme.primary), shape)
    Box(look)
}

/** The type badge at the top-start corner of a cover, when the book has a kind. */
@Composable
internal fun BadgeCorner(
    kind: BookKind?,
    modifier: Modifier = Modifier.fillMaxSize(),
) {
    if (kind != null) {
        Box(modifier.padding(GatunoSpacing.sm), contentAlignment = Alignment.TopStart) {
            BookTypeBadge(kind)
        }
    }
}
