package com.gatuno.features.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ids.LinkTarget
import com.gatuno.designsystem.components.atoms.AppFlowImage
import com.gatuno.designsystem.components.atoms.FlowImageSlot
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing

private val QuoteBar = 3.dp
private val RuleHeight = 1.dp

/** The room above the piece, which is no part of the text of it. */
internal val Gap.height: Dp
    get() =
        when (this) {
            Gap.None -> 0.dp
            Gap.Item -> GatunoSpacing.sm
            Gap.Block -> GatunoSpacing.xl
        }

/** What a piece needs besides itself: what a link opens and what is kept of its image. */
internal data class PieceEvents(
    val open: (LinkTarget) -> Unit,
    val image: FlowImageSlot,
)

/** One item of the text: its quotation bars and list markers, then its content. */
@Composable
internal fun TextPiece(
    piece: Piece,
    look: TextLook,
    events: PieceEvents,
) = Decorated(piece, 0, look, events)

@Composable
private fun Decorated(
    piece: Piece,
    level: Int,
    look: TextLook,
    events: PieceEvents,
) {
    val gap = piece.gap.height
    when (val decor = piece.decor.getOrNull(level)) {
        null -> Content(piece.content, look, events, Modifier.padding(top = gap))
        is Decor.Quote ->
            Quoted(if (decor.starts) gap else 0.dp, look.accent) {
                Decorated(piece, level + 1, quoted(look), events)
            }
        is Decor.Marker ->
            Row(Modifier.fillMaxWidth()) {
                Marker(decor, look, Modifier.padding(top = gap, end = GatunoSpacing.md))
                Box(Modifier.weight(1f)) { Decorated(piece, level + 1, look, events) }
            }
    }
}

/** The bar of a quotation beside [content], from [top] down. */
@Composable
private fun Quoted(
    top: Dp,
    accent: Color,
    content: @Composable () -> Unit,
) {
    Box(
        Modifier
            .fillMaxWidth()
            .drawBehind {
                drawRect(accent, Offset(0f, top.toPx()), Size(QuoteBar.toPx(), size.height - top.toPx()))
            }.padding(start = QuoteBar + GatunoSpacing.lg),
    ) { content() }
}

@Composable
private fun Marker(
    marker: Decor.Marker,
    look: TextLook,
    modifier: Modifier = Modifier,
) {
    Text(
        marker.text,
        // A continuation only keeps the room of the marker.
        modifier = modifier.then(if (marker.shown) Modifier else Modifier.clearAndSetSemantics {}),
        style = look.body,
        color = if (marker.shown) look.accent else Color.Transparent,
    )
}

/** A quotation is drawn in the soft text. */
private fun quoted(look: TextLook): TextLook =
    look.copy(
        body = look.body.copy(color = look.palette.textSoft),
        heading = look.heading.copy(color = look.palette.textSoft),
    )

@Composable
private fun Content(
    content: PieceContent,
    look: TextLook,
    events: PieceEvents,
    modifier: Modifier = Modifier,
) {
    when (content) {
        is PieceContent.Heading ->
            Text(
                rememberText(content, look, events),
                modifier = modifier.fillMaxWidth().semantics { heading() },
                style = if (content.level == 1) look.title else look.heading,
            )
        is PieceContent.Paragraph ->
            Text(rememberText(content, look, events), modifier = modifier.fillMaxWidth(), style = look.body)
        is PieceContent.Code -> CodePiece(content, look, modifier)
        is PieceContent.Rule ->
            Box(modifier.fillMaxWidth().height(RuleHeight).background(look.palette.border))
        is PieceContent.Image ->
            AppFlowImage(
                resource = ImageResource.Url(content.reference.value),
                contentDescription = content.alt.ifBlank { null },
                modifier = modifier,
                slot = events.image,
            )
        is PieceContent.Empty -> Box(modifier)
    }
}

/** The runs of a heading or a paragraph as the text that is drawn. */
@Composable
private fun rememberText(
    content: PieceContent,
    look: TextLook,
    events: PieceEvents,
): AnnotatedString {
    val open by rememberUpdatedState(events.open)
    return remember(content, look) {
        val runs =
            when (content) {
                is PieceContent.Heading -> content.runs
                is PieceContent.Paragraph -> content.runs
                else -> emptyList()
            }
        annotated(runs, look) { open(it) }
    }
}

@Composable
private fun CodePiece(
    code: PieceContent.Code,
    look: TextLook,
    modifier: Modifier = Modifier,
) {
    val top = if (code.first) GatunoRadius.md else 0.dp
    val bottom = if (code.last) GatunoRadius.md else 0.dp
    Box(
        modifier
            .fillMaxWidth()
            .background(look.palette.surface, RoundedCornerShape(top, top, bottom, bottom))
            .padding(
                start = GatunoSpacing.md,
                end = GatunoSpacing.md,
                top = if (code.first) GatunoSpacing.md else 0.dp,
                bottom = if (code.last) GatunoSpacing.md else 0.dp,
            ),
    ) {
        // A long line wraps. To scroll it sideways, the items of a long block would have to move
        // together and be as wide as its longest line, which may be more than an item can measure.
        Text(code.text, style = look.code)
    }
}
