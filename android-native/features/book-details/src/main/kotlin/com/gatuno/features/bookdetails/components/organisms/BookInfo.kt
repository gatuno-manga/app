package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.window.WindowClass
import com.gatuno.features.bookdetails.BookDetailsActions
import com.gatuno.features.bookdetails.PageScroll
import com.gatuno.features.bookdetails.components.molecules.BookAbout
import com.gatuno.features.bookdetails.components.molecules.BookAboutSkeleton
import com.gatuno.features.bookdetails.components.molecules.hasAbout
import com.gatuno.designsystem.R as DesignR

/** The header of the book and what it is about, which scroll as one. It tells [scroll] where the title is. */
@Composable
internal fun BookInfo(
    header: HeaderContent,
    window: WindowClass,
    scroll: PageScroll,
    actions: BookDetailsActions,
    modifier: Modifier = Modifier,
) {
    val top = remember { InfoTop() }
    val events =
        remember(actions, scroll) {
            HeaderEvents(
                onRead = { actions.open(it.destination) },
                onTitlePlace = { title ->
                    top.of(title)?.let {
                        scroll.titleTop = it
                        scroll.titleBottom = it + title.size.height
                    }
                },
            )
        }
    Column(
        modifier.fillMaxWidth().onPlaced { top.info = it }.loading(header),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
    ) {
        BookHeader(header, window, events)
        when {
            header.texts == null -> BookAboutSkeleton()
            header.texts.hasAbout -> BookAbout(header.texts)
        }
    }
}

/** Measures from the top of the info, which does not change when the page scrolls. */
private class InfoTop {
    var info: LayoutCoordinates? = null

    fun of(title: LayoutCoordinates): Int? =
        info
            ?.takeIf { it.isAttached }
            ?.localPositionOf(title, Offset.Zero)
            ?.y
            ?.toInt()
}

/** The skeleton is one item for a screen reader, which says that the book loads. */
@Composable
private fun Modifier.loading(header: HeaderContent): Modifier {
    if (header.texts != null) return this
    val loading = stringResource(DesignR.string.common_loading)
    return semantics(mergeDescendants = true) { contentDescription = loading }
}
