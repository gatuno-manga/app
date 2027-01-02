package com.gatuno.features.library.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.MeasurePolicy
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.library.components.atoms.SmallText

/** The least room for the texts beside a button, which grows with the font. */
private val RoomForTexts = 112.sp

/** The card of the page: the surface of the chapter tiles. */
@Composable
internal fun CardFrame(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(GatunoRadius.lg)
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .background(LocalGatunoColors.current.secondary60, shape)
                .border(1.dp, MaterialTheme.colorScheme.outline, shape)
                .padding(GatunoSpacing.lg),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        content = content,
    )
}

/** The name of a part of the page, a heading. */
@Composable
internal fun PartTitle(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(text, modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
}

/** The one action of a card: its label and what a tap does. */
@Immutable
internal data class CardAction(
    val label: String,
    val onClick: () -> Unit,
)

/** What a card says in two lines, and its action beside them, or under them when that leaves too little room. */
@Composable
internal fun CardHead(
    title: String,
    detail: String,
    action: CardAction,
    modifier: Modifier = Modifier,
) {
    Layout(
        content = {
            HeadTexts(title, detail)
            AppOutlinedButton(ButtonLabel(action.label), action.onClick)
        },
        modifier = modifier.fillMaxWidth(),
        measurePolicy = HeadLayout,
    )
}

/** The button has the width of its label, and the texts what is left. */
private val HeadLayout =
    MeasurePolicy { (texts, button), constraints ->
        val loose = constraints.copy(minWidth = 0, minHeight = 0)
        val action = button.measure(loose)
        val left = constraints.maxWidth - action.width - GatunoSpacing.md.roundToPx()
        val isBeside = left >= RoomForTexts.roundToPx()
        val words = texts.measure(if (isBeside) loose.copy(maxWidth = left) else loose)
        if (isBeside) {
            val height = maxOf(words.height, action.height)
            layout(constraints.maxWidth, height) {
                words.placeRelative(0, (height - words.height) / 2)
                action.placeRelative(constraints.maxWidth - action.width, (height - action.height) / 2)
            }
        } else {
            val under = words.height + GatunoSpacing.sm.roundToPx()
            layout(constraints.maxWidth, under + action.height) {
                words.placeRelative(0, 0)
                action.placeRelative(0, under)
            }
        }
    }

@Composable
private fun HeadTexts(
    title: String,
    detail: String,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
    ) {
        Text(title, style = MaterialTheme.typography.labelLarge)
        SmallText(detail)
    }
}
