package com.gatuno.features.browse.components.atoms

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.hideFromAccessibility
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.browse.components.BrowseIcons

private val MinHeight = 48.dp
private val LeadingIconSize = 20.dp
private val FocusedBorder = 2.dp
private const val QUIET_ALPHA = 0.5f

/** The fill of a [CompactField]: the quiet one of the search under the top bar, or the solid one of a sheet. */
internal enum class FieldFill { Quiet, Solid }

/** What a [CompactField] shows and does besides its text. The [label] is its accessible name. */
@Immutable
internal data class CompactFieldOptions(
    val label: String,
    val hint: String,
    val leadingIcon: ImageVector? = null,
    /** The label of the clear action, which shows while there is text; null for a field with none. */
    val clearLabel: String? = null,
    val keyboardType: KeyboardType = KeyboardType.Text,
    val fill: FieldFill = FieldFill.Solid,
)

/**
 * A single-line field with its hint inside, at least 48 dp high (`BOOK-A2`). The caller owns
 * [value]. What the field narrows follows its text, so the action of the keyboard puts it away.
 */
@Composable
internal fun CompactField(
    value: TextFieldValue,
    onValueChange: (TextFieldValue) -> Unit,
    options: CompactFieldOptions,
    modifier: Modifier = Modifier,
) {
    val interaction = remember { MutableInteractionSource() }
    val keyboard = LocalSoftwareKeyboardController.current
    val ink = MaterialTheme.colorScheme.onSurface
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.semantics { contentDescription = options.label },
        textStyle = MaterialTheme.typography.bodyMedium.copy(color = ink),
        keyboardOptions = KeyboardOptions(keyboardType = options.keyboardType, imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onAny = { keyboard?.hide() }),
        singleLine = true,
        interactionSource = interaction,
        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
        decorationBox = { field ->
            FieldFrame(options, interaction, onClear = clearOf(value, onValueChange)) {
                if (value.text.isEmpty()) Hint(options.hint)
                field()
            }
        },
    )
}

private fun clearOf(
    value: TextFieldValue,
    onValueChange: (TextFieldValue) -> Unit,
): (() -> Unit)? = if (value.text.isEmpty()) null else ({ onValueChange(TextFieldValue()) })

@Composable
private fun FieldFrame(
    options: CompactFieldOptions,
    interaction: MutableInteractionSource,
    onClear: (() -> Unit)?,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val clears = onClear != null && options.clearLabel != null
    Row(
        modifier =
            modifier
                .fieldSurface(options.fill, interaction)
                .defaultMinSize(minHeight = MinHeight)
                .padding(start = GatunoSpacing.md, end = if (clears) GatunoSpacing.xs else GatunoSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        if (options.leadingIcon != null) {
            Icon(options.leadingIcon, null, Modifier.size(LeadingIconSize), LocalGatunoColors.current.textSecondary)
        }
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) { content() }
        if (onClear != null && options.clearLabel != null) {
            AppIconButton(BrowseIcons.Close, options.clearLabel, onClear)
        }
    }
}

@Composable
private fun Modifier.fieldSurface(
    fill: FieldFill,
    interaction: MutableInteractionSource,
): Modifier {
    val focused by interaction.collectIsFocusedAsState()
    val scheme = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(GatunoRadius.lg)
    val solid = scheme.surfaceContainerHighest
    val border = if (focused) BorderStroke(FocusedBorder, scheme.primary) else BorderStroke(1.dp, scheme.outline)
    return background(if (fill == FieldFill.Quiet) solid.copy(alpha = QUIET_ALPHA) else solid, shape)
        .border(border, shape)
}

@Composable
private fun Hint(text: String) {
    Text(
        text = text,
        // The field is named by its label; the hint says the same.
        modifier = Modifier.semantics { hideFromAccessibility() },
        style = MaterialTheme.typography.bodyMedium,
        color = LocalGatunoColors.current.textSecondary,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}
