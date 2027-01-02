package com.gatuno.features.reader

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.TextBlock
import com.gatuno.core.ffi.TextListKind
import com.gatuno.core.ffi.TextSpan
import com.gatuno.core.ids.ImageSource
import com.gatuno.core.ids.LinkTarget

/** A run of text with what it is, and nothing of how it looks. */
@Immutable
internal data class Run(
    val text: String,
    val emphasis: Boolean = false,
    val strong: Boolean = false,
    val code: Boolean = false,
    val link: LinkTarget? = null,
)

/** What surrounds a piece, from the outside in. */
@Immutable
internal sealed interface Decor {
    /** The bar of a quotation. [starts] on its first piece, which the gap above stays clear of. */
    data class Quote(
        val starts: Boolean,
    ) : Decor

    /** The marker of a list item; only its first piece draws it, the others keep its room. */
    data class Marker(
        val text: String,
        val shown: Boolean,
    ) : Decor
}

/** What a piece draws. */
@Immutable
internal sealed interface PieceContent {
    data class Heading(
        val level: Int,
        val runs: List<Run>,
    ) : PieceContent

    data class Paragraph(
        val runs: List<Run>,
    ) : PieceContent

    /** Part of a block of code; [first] and [last] round the corners of the box it is part of. */
    data class Code(
        val text: String,
        val first: Boolean,
        val last: Boolean,
    ) : PieceContent

    data object Rule : PieceContent

    data class Image(
        val reference: ImageSource,
        val alt: String,
    ) : PieceContent

    /** A block with nothing to draw, which still is a place in the text. */
    data object Empty : PieceContent
}

/** The room above a piece. */
internal enum class Gap { None, Item, Block }

/**
 * One item of the text column: a block of the document, or a part of one. A list and a quotation
 * have a piece per block inside them, and a very long run of text is cut into several, so no item
 * is taller than the list can measure.
 *
 * [start] and [weight] are the characters of the block before the piece and in it: they say which
 * part of the block the piece is, whatever the size of the text.
 */
@Immutable
internal data class Piece(
    val block: Int,
    val start: Int,
    val weight: Int,
    val content: PieceContent,
    val decor: List<Decor>,
    val gap: Gap,
)

/** The longest text one piece holds, in characters. */
internal const val PIECE_CHARACTERS = 4_000

/** The most line breaks one piece holds: short lines would else make it too tall to measure. */
internal const val PIECE_LINES = 100

/** The pieces of [blocks], in reading order. Every block has at least one. */
internal fun piecesOf(
    blocks: List<TextBlock>,
    limit: Int = PIECE_CHARACTERS,
): List<Piece> {
    val out = mutableListOf<Piece>()
    blocks.forEachIndexed { index, block ->
        val flat = Flattener(limit)
        flat.block(block, emptyList())
        if (flat.parts.isEmpty()) flat.part(PieceContent.Empty, emptyList(), 0)
        var start = 0
        flat.parts.forEachIndexed { at, part ->
            out += part.copy(block = index, start = start, gap = if (at == 0) Gap.Block else part.gap)
            start += part.weight
        }
    }
    return out
}

private class Flattener(
    private val limit: Int,
) {
    /** The pieces of one block, whose index and start are set once they are all there. */
    val parts = mutableListOf<Piece>()

    fun part(
        content: PieceContent,
        decor: List<Decor>,
        characters: Int,
    ) {
        parts += Piece(0, 0, characters.coerceAtLeast(1), content, decor, Gap.Item)
    }

    /** A piece that goes on from the one before, with no room between them. */
    private fun more(
        content: PieceContent,
        decor: List<Decor>,
        characters: Int,
    ) {
        parts += Piece(0, 0, characters.coerceAtLeast(1), content, continued(decor), Gap.None)
    }

    fun block(
        block: TextBlock,
        decor: List<Decor>,
    ) {
        when (block) {
            is TextBlock.Heading -> runs(block.spans, decor) { PieceContent.Heading(block.level.toInt(), it) }
            is TextBlock.Paragraph -> runs(block.spans, decor) { PieceContent.Paragraph(it) }
            is TextBlock.ListBlock -> list(block, decor)
            is TextBlock.Quote -> quote(block.blocks, decor)
            is TextBlock.Code -> code(block.text, decor)
            is TextBlock.Rule -> part(PieceContent.Rule, decor, 1)
            is TextBlock.Image -> part(PieceContent.Image(block.reference, block.alt), decor, 1)
        }
    }

    private fun runs(
        spans: List<TextSpan>,
        decor: List<Decor>,
        content: (List<Run>) -> PieceContent,
    ) {
        split(runsOf(spans), limit).forEachIndexed { at, runs ->
            val characters = runs.sumOf { it.text.length }
            if (at == 0) part(content(runs), decor, characters) else more(content(runs), decor, characters)
        }
    }

    private fun code(
        text: String,
        decor: List<Decor>,
    ) {
        val cut = split(listOf(Run(text)), limit, Cut.Lines).map { runs -> runs.joinToString("") { it.text } }
        cut.forEachIndexed { at, chunk ->
            val content = PieceContent.Code(chunk.removeSuffix("\n"), at == 0, at == cut.lastIndex)
            if (at == 0) part(content, decor, chunk.length) else more(content, decor, chunk.length)
        }
    }

    private fun list(
        list: TextBlock.ListBlock,
        decor: List<Decor>,
    ) {
        list.items.forEachIndexed { index, item ->
            val marker =
                when (val kind = list.kind) {
                    is TextListKind.Bulleted -> "•"
                    is TextListKind.Numbered -> "${kind.start + index}."
                }
            inside(item.blocks, decor + Decor.Marker(marker, shown = true))
        }
    }

    private fun quote(
        blocks: List<TextBlock>,
        decor: List<Decor>,
    ) = inside(blocks, decor + Decor.Quote(starts = true))

    /** The blocks of a list item or a quotation: only the first piece opens what [decor] ends with. */
    private fun inside(
        blocks: List<TextBlock>,
        decor: List<Decor>,
    ) {
        var next = decor
        for (child in blocks) {
            val before = parts.size
            block(child, next)
            if (parts.size > before) next = continued(next)
        }
        // An item with nothing in it still shows its marker.
        if (next === decor) part(PieceContent.Paragraph(emptyList()), decor, 0)
    }

    private fun continued(decor: List<Decor>): List<Decor> =
        decor.map {
            when (it) {
                is Decor.Quote -> Decor.Quote(starts = false)
                is Decor.Marker -> it.copy(shown = false)
            }
        }
}

/** The runs of [spans], a forced line break as a new line. */
internal fun runsOf(spans: List<TextSpan>): List<Run> {
    val out = mutableListOf<Run>()

    fun walk(
        list: List<TextSpan>,
        style: Run,
    ) {
        for (span in list) {
            when (span) {
                is TextSpan.Text -> out += style.copy(text = span.text)
                is TextSpan.Code -> out += style.copy(text = span.text, code = true)
                is TextSpan.LineBreak -> out += style.copy(text = "\n")
                is TextSpan.Emphasis -> walk(span.spans, style.copy(emphasis = true))
                is TextSpan.Strong -> walk(span.spans, style.copy(strong = true))
                is TextSpan.Link -> walk(span.spans, style.copy(link = span.target))
            }
        }
    }
    walk(spans, Run(""))
    return out
}

/** Where a group of text may end. */
internal enum class Cut {
    /** At a space or a line break in the second half of the group, for prose. */
    Words,

    /** At a line break, for code, whose lines are not to be broken. */
    Lines,
}

/**
 * [runs] cut into groups of at most [limit] characters and [PIECE_LINES] line breaks, at the
 * places [cut] allows, or at the limit when the group has none.
 */
internal fun split(
    runs: List<Run>,
    limit: Int,
    cut: Cut = Cut.Words,
): List<List<Run>> {
    val text = runs.joinToString("") { it.text }
    val ends = cutsOf(text, limit, cut)
    if (ends.size == 1) return listOf(runs)
    val groups = mutableListOf<List<Run>>()
    var from = 0
    for (until in ends) {
        groups += slice(runs, from, until)
        from = until
    }
    return groups
}

/** The part of [runs] from the character [from] to before [until]. */
private fun slice(
    runs: List<Run>,
    from: Int,
    until: Int,
): List<Run> {
    var start = 0
    return runs.mapNotNull { run ->
        val first = (from - start).coerceIn(0, run.text.length)
        val last = (until - start).coerceIn(0, run.text.length)
        start += run.text.length
        if (first < last) run.copy(text = run.text.substring(first, last)) else null
    }
}

/** Where each group of [text] ends. */
private fun cutsOf(
    text: String,
    limit: Int,
    cut: Cut,
): List<Int> {
    val cuts = mutableListOf<Int>()
    var from = 0
    while (from < text.length) {
        from = cut.endOf(text, from, limit)
        cuts += from
    }
    return cuts.ifEmpty { listOf(0) }
}

/** Where the group of [text] that starts at [from] ends. */
private fun Cut.endOf(
    text: String,
    from: Int,
    limit: Int,
): Int {
    val tall = afterLines(text, from)
    val hard = minOf(from + limit, tall)
    return when {
        hard >= text.length -> text.length
        hard == tall -> tall
        else -> before(text, from, hard)
    }
}

/** The last place before [hard] where a group that starts at [from] may end, or [hard]. */
private fun Cut.before(
    text: String,
    from: Int,
    hard: Int,
): Int {
    val found =
        when (this) {
            Cut.Words ->
                text.lastIndexOfAny(charArrayOf(' ', '\n'), hard - 1).takeIf { it >= from + (hard - from) / 2 }
            Cut.Lines -> text.lastIndexOf('\n', hard - 1).takeIf { it >= from }
        }
    // Never between the two halves of one character.
    val halved = if (text[hard - 1].isHighSurrogate()) hard - 1 else hard
    return found?.let { it + 1 } ?: halved
}

/** The end of the [PIECE_LINES] lines of [text] that start at [from], or past the text. */
private fun afterLines(
    text: String,
    from: Int,
): Int {
    var at = from
    repeat(PIECE_LINES) {
        at = text.indexOf('\n', at) + 1
        if (at == 0) return text.length + 1
    }
    return at
}
