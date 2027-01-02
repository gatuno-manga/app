package com.gatuno.features.library

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.designsystem.components.molecules.OfflineBannerMessage
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.LibraryRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.library.components.organisms.LibraryOverlays
import com.gatuno.features.library.components.templates.LibraryFrame
import com.gatuno.features.library.components.templates.LibraryPage

/** The root of the Biblioteca tab: every download of the user, by book (`LIB-C1`, `DOWN-G5`). */
@Composable
fun LibraryScreen(context: ScreenContext) {
    val viewModel = screenViewModel<LibraryRoute, LibraryViewModel>(context.core, ::LibraryViewModel)
    val state = viewModel.state.collectAsState()
    val profile by viewModel.profile.collectAsState()
    val shown = remember(state) { LibraryShown(state) }
    var overlay by rememberSaveable { mutableStateOf<String?>(null) }
    var sort by rememberSaveable { mutableStateOf(DownloadsSort.LARGEST) }
    val actions =
        remember(viewModel, context.navigator, shown) {
            LibraryActions(
                open = context.navigator::open,
                send = viewModel::send,
                sortBy = { sort = it },
                overlay = { asked -> overlay = asked?.let { shown.opens(it) }?.saved() },
            )
        }
    // The object starts with the default, also after the process was recreated.
    LaunchedEffect(viewModel, sort) { viewModel.send(LibraryCommand.SortBy(sort)) }
    ArrangeOnReturn(actions)
    OfflineBannerMessage(R.string.library_offline_banner)
    LibraryPage(shown, LibraryFrame(profile, sort, context.tabReselected), actions)
    LibraryOverlays(overlay?.let(OpenOverlay::restored), shown, sort, actions)
}

/**
 * The rows keep their places while the user looks at them, and are sorted again each time the page comes
 * back: another tab, a page over this one or another app was shown.
 */
@Composable
private fun ArrangeOnReturn(actions: LibraryActions) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle, actions) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { actions.send(LibraryCommand.Arrange) }
    }
}
