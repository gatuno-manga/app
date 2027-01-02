package com.gatuno.features.browse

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
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import com.gatuno.core.ffi.BrowseState
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.designsystem.components.atoms.ProfileAction
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BookActionsHost
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.window.WindowClass
import com.gatuno.designsystem.window.currentWindowClass
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.TabReselected
import com.gatuno.featureapi.route.BrowseRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.browse.components.organisms.BooksList
import com.gatuno.features.browse.components.organisms.BooksListContent
import com.gatuno.features.browse.components.organisms.BooksRefresh
import com.gatuno.features.browse.components.organisms.BooksSearch
import com.gatuno.features.browse.components.organisms.BooksSheets

/** The books list of a destination: the ViewModel of its back-stack entry and the page. */
@Composable
fun BooksScreen(context: ScreenContext) {
    val viewModel = screenViewModel<BrowseRoute, BrowseViewModel>(context.core, ::BrowseViewModel)
    val state by viewModel.state.collectAsState()
    val profile by viewModel.profile.collectAsState()
    val actions =
        remember(viewModel, context.navigator) {
            BooksActions(context.navigator::open, viewModel::send, viewModel.bookActions::show)
        }
    BookActionsHost(viewModel.bookActions, onOpen = { actions.open(Destination.BookDetails(it)) }) {
        BooksPage(
            content = BooksContent(state, profile, viewModel.openingSearch, viewModel::filterFields),
            actions = actions,
            reselected = context.tabReselected,
        )
    }
}

/**
 * What the page draws. [profile] is null until its first value arrives, and [filterFields] answers
 * the fields of the open filter sheet, given the year of its draft.
 */
@Immutable
internal data class BooksContent(
    val state: BrowseState,
    val profile: ProfileSummary?,
    val openingSearch: String,
    val filterFields: (UInt?) -> FilterFields,
)

/** The top bar, the search and the list, with the sheets over them. */
@Composable
private fun BooksPage(
    content: BooksContent,
    actions: BooksActions,
    reselected: TabReselected,
) {
    val state = content.state
    var chosen by rememberSaveable { mutableStateOf<BooksSheet?>(null) }
    val shown = if (state.filterSheet != null) BooksSheet.Filters else chosen
    val openers = rememberSheetOpeners(shown)
    val list =
        BooksListContent(state, openers) { sheet ->
            if (sheet == BooksSheet.Filters) actions.send(BooksCommand.OpenFilters) else chosen = sheet
        }
    val sideSheet = shown == BooksSheet.Filters && currentWindowClass() == WindowClass.Expanded
    // The background of the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(
        // Behind the side sheet the page is not there for a screen reader (`BOOK-A4`).
        modifier = Modifier.fillMaxSize().then(if (sideSheet) Modifier.clearAndSetSemantics {} else Modifier),
        color = MaterialTheme.colorScheme.background,
    ) {
        // The bar takes the top inset, and the shell the side of its rail.
        Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End))) {
            BooksBar(content, actions)
            BooksRefresh(state, actions.send, Modifier.weight(1f)) { BooksList(list, actions, reselected) }
        }
    }
    BooksSheets(content, shown, actions.send, onClose = { chosen = null })
}

@Composable
private fun BooksBar(
    content: BooksContent,
    actions: BooksActions,
    modifier: Modifier = Modifier,
) {
    Column(modifier) {
        AppTopBar(stringResource(R.string.browse_books_title)) {
            ProfileAction(content.profile, onClick = { actions.open(Destination.SettingsHub) })
        }
        BooksSearch(
            opening = content.openingSearch,
            focus = content.state.focus,
            onCommand = actions.send,
            // In line with the title at every width, as in the frames.
            modifier = Modifier.padding(horizontal = GatunoSpacing.lg).padding(bottom = GatunoSpacing.sm),
        )
    }
}
