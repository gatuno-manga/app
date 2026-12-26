package com.gatuno.features.bookdetails.components.templates

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.book.LocalCoverTransitions
import com.gatuno.designsystem.components.molecules.BannerVisibility
import com.gatuno.designsystem.components.molecules.ErrorView
import com.gatuno.designsystem.components.molecules.OfflineBanner
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.components.organisms.TopBarGround
import com.gatuno.designsystem.theme.HeroColors
import com.gatuno.designsystem.window.WindowClass
import com.gatuno.designsystem.window.currentWindowClass
import com.gatuno.featureapi.window.StatusBarBackground
import com.gatuno.features.bookdetails.BookDetailsActions
import com.gatuno.features.bookdetails.BookDetailsCommand
import com.gatuno.features.bookdetails.PageContent
import com.gatuno.features.bookdetails.PageNearTheEnd
import com.gatuno.features.bookdetails.coverImage
import com.gatuno.features.bookdetails.message
import com.gatuno.features.bookdetails.rememberPageScroll
import com.gatuno.designsystem.R as DesignR

/**
 * `App/Template/Livro/Detalhe`: the top bar over the book, or over the view that says why there is none.
 * On a phone the page goes under the bar and the status bar, up to the title of the book.
 */
@Composable
internal fun BookDetailsPage(
    content: PageContent,
    actions: BookDetailsActions,
    modifier: Modifier = Modifier,
) {
    val room = rememberPageRoom()
    Surface(modifier.fillMaxSize().then(room.follow), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End))) {
            Box(Modifier.weight(1f)) {
                when (content) {
                    is PageContent.Book -> BookPage(content, room, actions)
                    is PageContent.Missing -> MissingBook(content, room, actions)
                }
            }
            val offline = (content as? PageContent.Book)?.offline ?: BannerVisibility.Hidden
            // Over the gesture area beside the rail; the bottom bar takes it on a phone.
            val inset = if (offline == BannerVisibility.Visible) room.bottom() else NoRoom
            OfflineBanner(offline, Modifier.padding(bottom = inset))
        }
    }
}

@Composable
private fun BoxScope.BookPage(
    content: PageContent.Book,
    room: PageRoom,
    actions: BookDetailsActions,
) {
    val window = currentWindowClass()
    val scroll = rememberPageScroll(window)
    val cover = coverOf(content)
    var picture by remember(cover) { mutableStateOf(false) }
    PageNearTheEnd(scroll.list, content.details) { actions.send(BookDetailsCommand.More) }
    BookBody(BookPlace(content, cover, window, scroll), room, actions, onPicture = { picture = it })
    val ground =
        when {
            scroll.pastTitle || window != WindowClass.Compact -> TopBarGround.Page
            picture -> TopBarGround.Picture
            else -> TopBarGround.Clear
        }
    Bar(if (scroll.pastTitle) content.details?.book?.title else null, ground, actions.back)
}

/** The cover of the book; while it loads, the one of the card that was tapped. */
@Composable
private fun coverOf(content: PageContent.Book): ImageResource? {
    val book = content.details?.book ?: return tappedCover(content.bookId)
    return remember(book.cover) { book.coverImage() }
}

@Composable
private fun tappedCover(book: BookId): ImageResource? = LocalCoverTransitions.current?.coverOf(book)

@Composable
private fun BoxScope.MissingBook(
    content: PageContent.Missing,
    room: PageRoom,
    actions: BookDetailsActions,
) {
    ErrorView(
        message = stringResource(content.failure.message),
        onRetry = { actions.send(BookDetailsCommand.Retry) },
        modifier = Modifier.padding(top = room.bar()),
    )
    Bar(title = null, TopBarGround.Page, actions.back)
}

/**
 * The bar is drawn over the page and read before it. Its actions are the slot of the book options (#580).
 */
@Composable
private fun Bar(
    title: String?,
    ground: TopBarGround,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    if (ground == TopBarGround.Picture) StatusBarBackground(HeroColors.scrim)
    AppTopBar(
        title = title,
        modifier =
            modifier.semantics {
                isTraversalGroup = true
                traversalIndex = -1f
            },
        back = BackAction(stringResource(DesignR.string.page_back), onBack),
        ground = ground,
    )
}
