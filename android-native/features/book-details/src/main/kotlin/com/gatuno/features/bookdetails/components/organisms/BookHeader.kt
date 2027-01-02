package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsReadCount
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.book.chapterNumberText
import com.gatuno.designsystem.book.detailsCover
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ImageCorners
import com.gatuno.designsystem.components.atoms.ImageStyle
import com.gatuno.designsystem.components.atoms.SkeletonBlock
import com.gatuno.designsystem.components.molecules.book.BookCover
import com.gatuno.designsystem.components.molecules.book.BookKind
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.window.WindowClass
import com.gatuno.features.bookdetails.BookTexts
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.ReadAction
import com.gatuno.features.bookdetails.ReadLabel
import com.gatuno.features.bookdetails.components.atoms.BookTag
import com.gatuno.features.bookdetails.components.molecules.QUIET_ALPHA
import com.gatuno.features.bookdetails.components.molecules.ReadCountBar
import com.gatuno.designsystem.R as DesignR

private val WideCover = ImageStyle.sized(DpSize(160.dp, 240.dp), ImageCorners.Large)
private val WideButton = 320.dp
private val ButtonHeight = 48.dp
private val TextSkeletons = listOf(DpSize(220.dp, 32.dp), DpSize(160.dp, 20.dp), DpSize(200.dp, 20.dp))

/** What the header draws. [texts] is null while the book loads; [cover] can be there before. */
@Immutable
internal data class HeaderContent(
    val bookId: BookId,
    val cover: ImageResource?,
    val texts: BookTexts?,
    val read: ReadAction,
    val count: BookDetailsReadCount?,
)

/** What the header reports: a tap on its button, and where its title was placed. */
@Immutable
internal class HeaderEvents(
    val onRead: (ReadAction.Read) -> Unit,
    val onTitlePlace: (LayoutCoordinates) -> Unit,
)

/**
 * `App/Organism/Livro/Cabeçalho`: the cover, the title, the authors, what the book is and the button that
 * reads it. The cover is above the texts, or beside them in a medium [window].
 */
@Composable
internal fun BookHeader(
    header: HeaderContent,
    window: WindowClass,
    events: HeaderEvents,
    modifier: Modifier = Modifier,
) {
    if (window == WindowClass.Medium) {
        Row(
            modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Cover(header, WideCover)
            Texts(header, TextAlign.Start, events, Modifier.weight(1f))
        }
    } else {
        Column(
            modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Cover(header, ImageStyle.Cover)
            Texts(header, TextAlign.Center, events, Modifier.fillMaxWidth())
        }
    }
}

/** It says nothing, so that the title is read once (`BOOK-A6`). */
@Composable
private fun Cover(
    header: HeaderContent,
    style: ImageStyle,
) {
    val place = Modifier.detailsCover(header.bookId)
    if (header.cover == null && header.texts == null) {
        SkeletonBlock(style.size.width, style.size.height, place.clip(RoundedCornerShape(GatunoRadius.lg)))
    } else {
        BookCover(header.cover, style, place)
    }
}

@Composable
private fun Texts(
    header: HeaderContent,
    align: TextAlign,
    events: HeaderEvents,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier,
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        horizontalAlignment = if (align == TextAlign.Center) Alignment.CenterHorizontally else Alignment.Start,
    ) {
        if (header.texts == null) {
            TextSkeletons.forEach { SkeletonBlock(it.width, it.height) }
        } else {
            Names(header.texts, align, events.onTitlePlace)
            Facts(header.texts)
        }
        val width = if (align == TextAlign.Center) Modifier else Modifier.widthIn(max = WideButton)
        ReadButton(header.read, events.onRead, width.fillMaxWidth())
        if (header.count != null) ReadCountBar(header.count, width.fillMaxWidth())
    }
}

@Composable
private fun Names(
    book: BookTexts,
    align: TextAlign,
    onTitlePlace: (LayoutCoordinates) -> Unit,
    modifier: Modifier = Modifier,
) {
    val color = MaterialTheme.colorScheme.onSurface
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
        Text(
            text = book.title,
            modifier = Modifier.fillMaxWidth().onPlaced(onTitlePlace).semantics { heading() },
            style = MaterialTheme.typography.headlineSmall,
            color = color,
            textAlign = align,
        )
        if (book.authors != null) {
            Text(
                text = book.authors,
                modifier = Modifier.fillMaxWidth(),
                style = MaterialTheme.typography.bodyMedium,
                color = color.copy(alpha = QUIET_ALPHA),
                textAlign = align,
            )
        }
    }
}

/** The type, the chapter count and the year, said as one item. */
@Composable
private fun Facts(
    book: BookTexts,
    modifier: Modifier = Modifier,
) {
    val kind = book.kind?.let { kindText(it) }
    val chapters = book.chapters?.let { countText(it) }
    val year = book.year?.toString()
    val said = listOfNotNull(kind, chapters, year)
    if (said.isEmpty()) return
    FlowRow(
        modifier = modifier.clearAndSetSemantics { contentDescription = said.joinToString() },
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        if (kind != null) BookTag(kind)
        if (chapters != null) Fact(chapters)
        if (year != null) Fact(if (chapters == null) year else "· $year")
    }
}

@Composable
private fun Fact(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurface.copy(alpha = QUIET_ALPHA),
    )
}

@Composable
private fun kindText(kind: BookKind): String =
    stringResource(
        when (kind) {
            BookKind.Manga -> DesignR.string.book_type_manga
            BookKind.Manhwa -> DesignR.string.book_type_manhwa
            BookKind.Manhua -> DesignR.string.book_type_manhua
            BookKind.Book -> DesignR.string.book_type_book
            BookKind.Other -> DesignR.string.book_type_other
        },
    )

/** Zero has a text of its own: the plural rules of Portuguese make it a singular. */
@Composable
private fun countText(chapters: Int): String =
    if (chapters == 0) {
        stringResource(R.string.book_details_chapters_zero)
    } else {
        pluralStringResource(R.plurals.book_details_chapters, chapters, chapters)
    }

@Composable
private fun ReadButton(
    read: ReadAction,
    onRead: (ReadAction.Read) -> Unit,
    modifier: Modifier = Modifier,
) {
    when (read) {
        ReadAction.None -> Unit
        ReadAction.Pending -> SkeletonBlock(WideButton, ButtonHeight, modifier)
        is ReadAction.Read -> LabelledReadButton(read.label, { onRead(read) }, modifier)
    }
}

/** With the number of its chapter, it is read aloud as a sentence and not with the dot it is drawn with. */
@Composable
private fun LabelledReadButton(
    label: ReadLabel,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val number = (label as? ReadLabel.Continue)?.number?.let { chapterNumberText(it) }
    if (number == null) {
        val text =
            when (label) {
                ReadLabel.Start -> R.string.book_details_books_start_reading
                is ReadLabel.Continue -> R.string.book_details_books_continue_reading
            }
        AppButton(ButtonLabel(stringResource(text)), onClick, modifier)
    } else {
        val spoken = stringResource(R.string.book_details_books_continue_chapter_spoken, number)
        AppButton(
            ButtonLabel(stringResource(R.string.book_details_books_continue_chapter, number)),
            onClick,
            modifier.semantics { contentDescription = spoken },
        )
    }
}
