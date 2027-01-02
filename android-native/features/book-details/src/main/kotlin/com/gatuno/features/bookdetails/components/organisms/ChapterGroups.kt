package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.bookdetails.BookDetailsActions
import com.gatuno.features.bookdetails.BookDetailsCommand
import com.gatuno.features.bookdetails.ChapterItem
import com.gatuno.features.bookdetails.RowPlace
import com.gatuno.features.bookdetails.components.molecules.ChapterGroupHeading
import com.gatuno.features.bookdetails.components.molecules.GroupBox

private val GroupIndent = 14.dp
private val GuideStart = 4.dp
private val GuideWidth = 2.dp

/** The rows of a group are indented beside a guide line, which ends with the last of them. */
@Composable
internal fun Modifier.grouped(place: RowPlace): Modifier {
    if (place == RowPlace.Plain) return this
    val color = MaterialTheme.colorScheme.outline
    val last = place == RowPlace.GroupedLast
    return drawBehind {
        val bottom = if (last) size.height - GatunoSpacing.sm.toPx() else size.height
        val x = GuideStart.toPx()
        drawLine(color, Offset(x, 0f), Offset(x, bottom), GuideWidth.toPx())
    }.padding(start = GroupIndent)
}

/** The heading of a group, which is its checkbox while chapters are picked. */
@Composable
internal fun Heading(
    item: ChapterItem.Heading,
    selecting: Boolean,
    actions: BookDetailsActions,
    modifier: Modifier = Modifier,
) {
    val box =
        remember(item, selecting, actions) {
            val toggle = { actions.send(BookDetailsCommand.ToggleGroup(item.first)) }
            GroupBox(item.pick, toggle).takeIf { selecting }
        }
    ChapterGroupHeading(item.group, box, modifier)
}
