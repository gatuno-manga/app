package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BookDetailsNotice
import com.gatuno.designsystem.components.molecules.AppSnackbarHost
import com.gatuno.features.bookdetails.DownloadsShown
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.text

/**
 * Says once what the last action on the downloads could not do, and then calls [onShow]. The one that
 * needs an account has the action [onSignIn] (`DOWN-R2`). One that is cut short, as the screen leaves, is
 * not told yet.
 */
@Composable
internal fun DownloadNotices(
    downloads: DownloadsShown,
    onSignIn: () -> Unit,
    onShow: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val notice by remember(downloads) { derivedStateOf { downloads.book.notice } }
    val host = remember { SnackbarHostState() }
    val message = notice?.text()
    val signIn = stringResource(R.string.book_details_books_download_sign_in)
    val action = signIn.takeIf { notice == BookDetailsNotice.SignInNeeded }
    val told by rememberUpdatedState(onShow)
    val accepted by rememberUpdatedState(onSignIn)
    LaunchedEffect(notice) {
        if (notice == null) return@LaunchedEffect
        val answer = message?.let { host.showSnackbar(it, action, duration = SnackbarDuration.Long) }
        told()
        if (answer == SnackbarResult.ActionPerformed) accepted()
    }
    AppSnackbarHost(host, modifier)
}
