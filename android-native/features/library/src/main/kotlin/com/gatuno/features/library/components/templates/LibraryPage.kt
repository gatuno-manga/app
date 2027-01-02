package com.gatuno.features.library.components.templates

import androidx.compose.foundation.layout.Box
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.designsystem.components.DownloadActionIcons
import com.gatuno.designsystem.components.DownloadIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.LoadingIndicator
import com.gatuno.designsystem.components.atoms.LoadingSize
import com.gatuno.designsystem.components.atoms.ProfileAction
import com.gatuno.designsystem.components.molecules.EmptyAction
import com.gatuno.designsystem.components.molecules.EmptyView
import com.gatuno.designsystem.components.molecules.ErrorView
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.window.currentWindowClass
import com.gatuno.featureapi.TabReselected
import com.gatuno.features.library.LibraryActions
import com.gatuno.features.library.LibraryBody
import com.gatuno.features.library.LibraryCommand
import com.gatuno.features.library.LibraryOverlay
import com.gatuno.features.library.LibraryShown
import com.gatuno.features.library.R
import com.gatuno.features.library.components.organisms.LibraryNotices
import kotlinx.coroutines.delay

/** The records are read in milliseconds: an indicator that comes at once would only flicker. */
private const val PATIENCE_MS = 400L

/** What the page draws beside the downloads. [profile] is null until the first summary arrives. */
@Immutable
internal data class LibraryFrame(
    val profile: ProfileSummary?,
    val sort: DownloadsSort,
    val reselected: TabReselected,
)

/** The top bar over the downloads, or over the one view that says why there are none. */
@Composable
internal fun LibraryPage(
    shown: LibraryShown,
    frame: LibraryFrame,
    actions: LibraryActions,
    modifier: Modifier = Modifier,
) {
    Surface(modifier = modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        // The bar takes the top inset, and the shell the bottom one of a phone and the side of its rail.
        Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End))) {
            AppTopBar(title = stringResource(R.string.library_library_title)) {
                if (shown.body == LibraryBody.Books) {
                    AppIconButton(
                        icon = DownloadActionIcons.More,
                        contentDescription = stringResource(R.string.library_options),
                        onClick = { actions.overlay(LibraryOverlay.Options) },
                    )
                }
                ProfileAction(frame.profile, onClick = { actions.open(Destination.SettingsHub) })
            }
            Box(Modifier.weight(1f)) {
                Body(shown, frame, actions)
                LibraryNotices(shown, actions, Modifier.align(Alignment.BottomCenter))
            }
        }
    }
}

@Composable
private fun Body(
    shown: LibraryShown,
    frame: LibraryFrame,
    actions: LibraryActions,
) {
    val window = currentWindowClass()
    val message = Modifier.padding(bottom = bottomInset(window))
    when (shown.body) {
        LibraryBody.Loading -> Waiting(message)
        LibraryBody.Books -> LibraryList(shown, LibraryLayout(window, frame), actions)
        LibraryBody.Failed ->
            ErrorView(
                message = stringResource(R.string.library_load_failed),
                onRetry = { actions.send(LibraryCommand.Reload) },
                modifier = message,
            )
        LibraryBody.Empty -> NoDownloads(actions, message)
    }
}

@Composable
private fun NoDownloads(
    actions: LibraryActions,
    modifier: Modifier = Modifier,
) {
    val explore = ButtonLabel(stringResource(R.string.library_explore))
    EmptyView(
        icon = DownloadIcons.Download,
        title = stringResource(R.string.library_empty_title),
        message = stringResource(R.string.library_empty_body),
        modifier = modifier,
        action = EmptyAction(explore, { actions.open(Destination.Browse(LaunchIntent(focus = null, sort = null))) }),
    )
}

@Composable
private fun Waiting(modifier: Modifier = Modifier) {
    var isLong by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        delay(PATIENCE_MS)
        isLong = true
    }
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        if (isLong) LoadingIndicator(LoadingSize.Large)
    }
}
