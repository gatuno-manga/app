package com.gatuno.features.library.components.organisms

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.molecules.AppSnackbarHost
import com.gatuno.features.library.LibraryActions
import com.gatuno.features.library.LibraryCommand
import com.gatuno.features.library.LibraryShown
import com.gatuno.designsystem.R as DesignR

/** Says once what the last action on the downloads could not do. One cut short, as the page leaves, is not told yet. */
@Composable
internal fun LibraryNotices(
    shown: LibraryShown,
    actions: LibraryActions,
    modifier: Modifier = Modifier,
) {
    val host = remember { SnackbarHostState() }
    val message = stringResource(DesignR.string.downloads_action_failed)
    val notice = shown.notice
    LaunchedEffect(notice) {
        if (notice == null) return@LaunchedEffect
        host.showSnackbar(message)
        actions.send(LibraryCommand.NoticeTold)
    }
    AppSnackbarHost(host, modifier)
}
