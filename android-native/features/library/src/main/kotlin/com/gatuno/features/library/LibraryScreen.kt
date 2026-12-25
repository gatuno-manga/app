package com.gatuno.features.library

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.core.stream.profileSummary
import com.gatuno.designsystem.components.molecules.EmptyView
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.featureapi.ScreenContext
import com.gatuno.features.library.components.BookmarkIcon
import com.gatuno.features.library.components.atoms.ProfileAction
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch

/**
 * The root of the Biblioteca tab: the title bar with the profile action over the "coming soon"
 * view (`LIB-C1`). It loads nothing, so it is the same for everyone and offline (`LIB-C2`,
 * `LIB-O1`); only the profile action follows the signed-in user.
 */
@Composable
fun LibraryScreen(context: ScreenContext) {
    val summaries = remember(context.core) { context.core.profileSummaries() }
    val profile by summaries.collectAsState(initial = null)
    LibraryPlaceholder(profile = profile, onProfileClick = { context.navigator.open(Destination.SettingsHub) })
}

/** The summary of the user. A core that refuses (a server change) ends it: the last value stays. */
private fun Core.profileSummaries(): Flow<ProfileSummary> =
    account().profileSummary().catch { refusal -> if (refusal !is ErrorCode) throw refusal }

/** The placeholder, over plain data; [profile] is null until the first summary arrives. */
@Composable
private fun LibraryPlaceholder(
    profile: ProfileSummary?,
    onProfileClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(modifier = modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        // The bar takes the top inset, and the shell the bottom one and the side of its rail.
        Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End))) {
            AppTopBar(title = stringResource(R.string.library_library_title)) {
                ProfileAction(profile, onProfileClick)
            }
            EmptyView(
                icon = BookmarkIcon,
                title = stringResource(R.string.library_library_coming_soon_title),
                message = stringResource(R.string.library_library_coming_soon_body),
                modifier = Modifier.weight(1f),
            )
        }
    }
}
