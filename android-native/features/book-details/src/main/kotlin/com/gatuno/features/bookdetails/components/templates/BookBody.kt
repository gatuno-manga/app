package com.gatuno.features.bookdetails.components.templates

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.window.WindowClass
import com.gatuno.features.bookdetails.BookDetailsActions
import com.gatuno.features.bookdetails.DownloadsShown
import com.gatuno.features.bookdetails.PageContent
import com.gatuno.features.bookdetails.PageScroll
import com.gatuno.features.bookdetails.SavedNote
import com.gatuno.features.bookdetails.components.organisms.BookInfo
import com.gatuno.features.bookdetails.components.organisms.ChaptersContent
import com.gatuno.features.bookdetails.components.organisms.CoverBackdrop
import com.gatuno.features.bookdetails.components.organisms.HeaderContent
import com.gatuno.features.bookdetails.components.organisms.chapterList
import com.gatuno.features.bookdetails.components.organisms.rememberChapters
import com.gatuno.features.bookdetails.countedLanguage
import com.gatuno.features.bookdetails.texts

/** The info pane from 840 dp; the chapters take the rest. */
private val InfoPane = 384.dp
private val PageEnd = 32.dp

/** The book, its cover and where it is drawn. */
@Immutable
internal data class BookPlace(
    val content: PageContent.Book,
    val cover: ImageResource?,
    val window: WindowClass,
    val scroll: PageScroll,
    val downloads: DownloadsShown,
    val selecting: Boolean,
)

/** What the layouts draw, the room the bar takes and the room at the end. */
@Immutable
private class BodyParts(
    val header: HeaderContent,
    val chapters: ChaptersContent,
    val padding: PaddingValues,
)

/**
 * One column, or from 840 dp the info of the book and its chapters as two panes that scroll on their own.
 * [onPicture] is told whether the blurred cover shows behind the header, which only a phone has.
 */
@Composable
internal fun BookBody(
    place: BookPlace,
    room: PageRoom,
    actions: BookDetailsActions,
    onPicture: (Boolean) -> Unit,
) {
    val parts = partsOf(place, room)
    if (place.window == WindowClass.Expanded) {
        TwoPanes(parts, place, actions)
    } else {
        Box(Modifier.fillMaxSize()) {
            if (place.cover != null && place.window == WindowClass.Compact) {
                CoverBackdrop(place.cover, place.scroll::infoOffset, onPicture)
            }
            OneColumn(parts, place, actions)
        }
    }
}

@Composable
private fun partsOf(
    place: BookPlace,
    room: PageRoom,
): BodyParts {
    val details = place.content.details
    val texts = remember(details?.book) { details?.book?.texts() }
    // The banner or the actions of the selection have the end of the page then, and its room.
    val inset = if (place.content.note != SavedNote.None || place.selecting) NoRoom else room.bottom()
    val edge = place.window.edge
    return BodyParts(
        header =
            HeaderContent(
                bookId = place.content.bookId,
                cover = place.cover,
                texts = texts,
                read = place.content.read,
                count = details?.read,
                countLanguage = details?.countedLanguage(LocalConfiguration.current.locales[0]),
            ),
        chapters = rememberChapters(details, place.downloads, place.selecting),
        padding = PaddingValues(edge, room.bar() + GatunoSpacing.sm, edge, PageEnd + inset),
    )
}

@Composable
private fun OneColumn(
    parts: BodyParts,
    place: BookPlace,
    actions: BookDetailsActions,
    modifier: Modifier = Modifier,
) {
    LazyColumn(modifier.fillMaxSize(), place.scroll.list, parts.padding) {
        item(key = "info", contentType = "info") {
            BookInfo(
                parts.header,
                place.window,
                place.scroll,
                actions,
                Modifier.padding(bottom = GatunoSpacing.x2l),
            )
        }
        chapterList(parts.chapters, actions)
    }
}

@Composable
private fun TwoPanes(
    parts: BodyParts,
    place: BookPlace,
    actions: BookDetailsActions,
    modifier: Modifier = Modifier,
) {
    val edge: Dp = place.window.edge
    val pane = Modifier.fillMaxHeight().semantics { isTraversalGroup = true }
    Row(modifier.fillMaxSize()) {
        Box(pane.verticalScroll(place.scroll.info).padding(parts.padding)) {
            BookInfo(parts.header, place.window, place.scroll, actions, Modifier.width(InfoPane))
        }
        LazyColumn(pane.weight(1f).padding(end = edge), place.scroll.list, parts.padding.withoutSides()) {
            // The place of the info in the one column, so that both have the chapters at the same index.
            item(key = "info", contentType = "info") {}
            chapterList(parts.chapters, actions)
        }
    }
}

private fun PaddingValues.withoutSides(): PaddingValues =
    PaddingValues(top = calculateTopPadding(), bottom = calculateBottomPadding())
