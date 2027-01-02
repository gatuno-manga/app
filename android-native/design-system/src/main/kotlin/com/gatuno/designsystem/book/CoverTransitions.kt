package com.gatuno.designsystem.book

import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.SharedTransitionScope
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ids.BookId

/**
 * Where a card draws the cover of [book]: [place] tells it from the other cards of its page, since a
 * page can show a book more than once (the rows of the home).
 */
@Immutable
data class CoverSpot(
    val book: BookId,
    val place: String,
)

/** The cover of a card on one entry of a stack: what the two ends of a transition share. */
@Immutable
internal data class CoverKey(
    val page: String,
    val place: String,
    val book: BookId,
)

/** The card that opened a book, and its cover, which the details draw until the book is loaded. */
@Immutable
internal data class TappedCover(
    val key: CoverKey,
    val cover: ImageResource?,
)

/**
 * The transition of a cover from the card that was tapped to the details of its book, and back
 * (`BOOK-C12`), within one navigation host. A cover is shared under the place of its card, so of two
 * cards with one book only the tapped one takes part. It remembers the card and nothing of the pages.
 */
@Stable
class CoverTransitions internal constructor(
    internal val scope: SharedTransitionScope,
    private val taps: MutableMap<BookId, TappedCover>,
    private val page: CoverPage?,
) {
    internal fun on(page: CoverPage) = CoverTransitions(scope, taps, page)

    /** Says that the card at [spot] opens its book. */
    fun tapped(
        spot: CoverSpot,
        cover: ImageResource?,
    ) {
        val page = page ?: return
        taps[spot.book] = TappedCover(CoverKey(page.id, spot.place, spot.book), cover)
    }

    /** The cover of the card that opened [book], or null when it was not a card of this stack. */
    fun coverOf(book: BookId): ImageResource? = taps[book]?.cover

    internal fun keyOf(spot: CoverSpot): CoverKey? = page?.let { CoverKey(it.id, spot.place, spot.book) }

    internal fun keyOfDetails(book: BookId): CoverKey? = taps[book]?.key

    internal val visibility: AnimatedVisibilityScope? get() = page?.scope
}

/** An entry of the stack: its [id], and the [scope] in which it enters and leaves. */
@Immutable
internal class CoverPage(
    val id: String,
    val scope: AnimatedVisibilityScope,
)

/** Null where there is no navigation host, as in the test of a screen: a cover then stays in place. */
val LocalCoverTransitions = staticCompositionLocalOf<CoverTransitions?> { null }

/** Goes around the navigation host whose pages share the covers of books. */
@OptIn(ExperimentalSharedTransitionApi::class)
@Composable
fun CoverTransitionLayout(
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    // Saved, so that the way back finds its card also after a rotation.
    val taps = rememberSaveable(saver = TapsSaver) { mutableStateMapOf() }
    SharedTransitionLayout(modifier) {
        val transitions = remember(this, taps) { CoverTransitions(this, taps, null) }
        CompositionLocalProvider(LocalCoverTransitions provides transitions, content = content)
    }
}

/** Goes around the page of the entry [id], which [scope] shows and hides. */
@Composable
fun CoverTransitionPage(
    id: String,
    scope: AnimatedVisibilityScope,
    content: @Composable () -> Unit,
) {
    val host = LocalCoverTransitions.current
    val transitions = remember(host, id, scope) { host?.on(CoverPage(id, scope)) }
    CompositionLocalProvider(LocalCoverTransitions provides transitions, content = content)
}

/** The covers are not saved: a page that is restored has its book, or loads it. */
private val TapsSaver: Saver<MutableMap<BookId, TappedCover>, Any> =
    listSaver(
        save = { taps -> taps.values.flatMap { listOf(it.key.page, it.key.place, it.key.book.value) } },
        restore = { saved ->
            mutableStateMapOf<BookId, TappedCover>().apply {
                saved.chunked(KEY_FIELDS).forEach { (page, place, book) ->
                    put(BookId(book), TappedCover(CoverKey(page, place, BookId(book)), cover = null))
                }
            }
        },
    )

private const val KEY_FIELDS = 3

/** The cover of a card at [spot]; null for a card that opens nothing. */
@Composable
fun Modifier.cardCover(spot: CoverSpot?): Modifier {
    val transitions = LocalCoverTransitions.current
    return sharedCover(transitions, spot?.let { transitions?.keyOf(it) })
}

/** The cover of the details of [book]. */
@Composable
fun Modifier.detailsCover(book: BookId): Modifier {
    val transitions = LocalCoverTransitions.current
    return sharedCover(transitions, transitions?.keyOfDetails(book))
}

/** One cover fades only while the other is whole, so that the page never shows through the two. */
private const val COVER_FADE = 150

/**
 * The bounds are shared and not the picture alone: each end loads its own size of it, and the one that
 * leaves shows until the other is there. The picture is measured again on the way, because the row
 * crops it to another shape.
 */
@OptIn(ExperimentalSharedTransitionApi::class)
@Composable
private fun Modifier.sharedCover(
    transitions: CoverTransitions?,
    key: CoverKey?,
): Modifier {
    val visibility = transitions?.visibility
    if (key == null || visibility == null) return this
    return with(transitions.scope) {
        sharedBounds(
            sharedContentState = rememberSharedContentState(key),
            animatedVisibilityScope = visibility,
            enter = fadeIn(tween(COVER_FADE)),
            exit = fadeOut(tween(COVER_FADE, delayMillis = COVER_FADE)),
            resizeMode = SharedTransitionScope.ResizeMode.RemeasureToBounds,
        )
    }
}

/** [open], after saying that the card at [spot] was tapped. */
@Composable
fun openingFrom(
    spot: CoverSpot?,
    cover: ImageResource?,
    open: () -> Unit,
): () -> Unit {
    val transitions = LocalCoverTransitions.current
    return {
        if (spot != null) transitions?.tapped(spot, cover)
        open()
    }
}
