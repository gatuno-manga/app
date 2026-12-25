package com.gatuno.features.browse.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.browse.components.BrowseIcons

private val Target = 48.dp
private val ChipHeight = 30.dp

/** Inside [ChipHeight] at font scale 1.0; it keeps a larger text off the border. */
private val ChipPaddingVertical = GatunoSpacing.xs
private val GlyphSize = 12.dp

/**
 * The colours of a chip (`Core/Atom/Filtro/Ativo`). The badge tokens stand in for the yellow, the cyan
 * and the lilac of the frames, which are not legible as text on the light theme.
 */
internal enum class ChipTone { Neutral, Year, Type, Tag, Excluded, Author, Sensitive }

@Immutable
private class ChipColors(
    val fill: Color,
    val border: Color,
    val ink: Color,
)

@Composable
private fun ChipTone.colors(): ChipColors {
    val scheme = MaterialTheme.colorScheme
    val colors = LocalGatunoColors.current
    return when (this) {
        ChipTone.Neutral -> ChipColors(scheme.surfaceContainerHighest, scheme.outline, scheme.onSurface)
        ChipTone.Year ->
            ChipColors(colors.badgePublicationBg, colors.badgePublicationBorder, colors.badgePublicationText)
        ChipTone.Type -> ChipColors(colors.primary15, colors.primary40, scheme.primary)
        ChipTone.Tag, ChipTone.Author ->
            ChipColors(colors.badgeAuthorBg, colors.badgeAuthorBorder, colors.badgeAuthorText)
        ChipTone.Excluded -> ChipColors(colors.danger15, colors.danger40, scheme.error)
        ChipTone.Sensitive ->
            ChipColors(colors.badgeSensitiveBg, colors.badgeSensitiveBorder, colors.badgeSensitiveText)
    }
}

/**
 * A value the list is filtered by. The whole chip is the remove action, in a 48 dp target, and
 * [removeLabel] is its accessible name (`BOOK-C6`).
 */
@Composable
internal fun ActiveFilterChip(
    text: String,
    tone: ChipTone,
    removeLabel: String,
    onRemove: () -> Unit,
    modifier: Modifier = Modifier,
) {
    ChipTarget(
        modifier
            .clickable(role = Role.Button, onClick = onRemove)
            .clearAndSetSemantics { contentDescription = removeLabel },
    ) {
        ChipBody(text, tone, trailing = BrowseIcons.Close)
    }
}

/** An option that is chosen or not: a book type, a sensitive-content class or an author. */
@Composable
internal fun OptionChip(
    text: String,
    chosen: Boolean,
    onChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    ChipTarget(modifier.toggleable(chosen, role = Role.Checkbox, onValueChange = onChange)) {
        ChipBody(text, if (chosen) ChipTone.Type else ChipTone.Neutral)
    }
}

/** What a [TagChip] shows: whether the tag is off, included or excluded, and how it is said. */
@Immutable
internal data class TagChipLook(
    val tone: ChipTone,
    val state: String,
    /** What the next tap does. */
    val action: String,
)

/** A tag, which a tap takes from off to included, to excluded and back. It says which one it is. */
@Composable
internal fun TagChip(
    text: String,
    look: TagChipLook,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    ChipTarget(
        modifier
            .clickable(onClickLabel = look.action, role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) { stateDescription = look.state },
    ) {
        ChipBody(text, look.tone, leading = if (look.tone == ChipTone.Excluded) BrowseIcons.Close else null)
    }
}

/** The 48 dp target around a chip that is drawn smaller. */
@Composable
private fun ChipTarget(
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Box(modifier.heightIn(min = Target).widthIn(min = Target), contentAlignment = Alignment.Center) { content() }
}

@Composable
private fun ChipBody(
    text: String,
    tone: ChipTone,
    leading: ImageVector? = null,
    trailing: ImageVector? = null,
) {
    val colors = tone.colors()
    // An applied value is a pill, and an option is not.
    val shape = RoundedCornerShape(if (trailing != null) GatunoRadius.pill else GatunoRadius.md)
    Row(
        modifier = Modifier.chipSurface(colors, shape).padding(GatunoSpacing.md, ChipPaddingVertical),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        if (leading != null) Icon(leading, null, Modifier.size(GlyphSize), colors.ink)
        Text(
            text = text,
            modifier = Modifier.weight(1f, fill = false),
            style = MaterialTheme.typography.labelMedium,
            color = colors.ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (trailing != null) Icon(trailing, null, Modifier.size(GlyphSize), colors.ink)
    }
}

private fun Modifier.chipSurface(
    colors: ChipColors,
    shape: Shape,
): Modifier = heightIn(min = ChipHeight).clip(shape).background(colors.fill).border(1.dp, colors.border, shape)
