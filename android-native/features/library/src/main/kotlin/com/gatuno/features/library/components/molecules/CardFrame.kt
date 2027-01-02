package com.gatuno.features.library.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.library.components.atoms.SmallText

/** From this font scale a button beside a text leaves it too little room, and goes under it. */
private const val STACKED_FROM = 1.5f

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

/** What a card says in two lines, and its action beside them, or under them with large text. */
@Composable
internal fun CardHead(
    title: String,
    detail: String,
    action: CardAction,
    modifier: Modifier = Modifier,
) {
    if (LocalDensity.current.fontScale >= STACKED_FROM) {
        Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
            HeadTexts(title, detail)
            AppOutlinedButton(ButtonLabel(action.label), action.onClick)
        }
    } else {
        Row(
            modifier = modifier,
            horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            HeadTexts(title, detail, Modifier.weight(1f))
            AppOutlinedButton(ButtonLabel(action.label), action.onClick)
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
