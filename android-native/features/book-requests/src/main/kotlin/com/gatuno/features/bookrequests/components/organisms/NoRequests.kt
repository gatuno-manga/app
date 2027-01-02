package com.gatuno.features.bookrequests.components.organisms

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BookRequestFailure
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.molecules.CertificateErrorView
import com.gatuno.designsystem.components.molecules.ErrorView
import com.gatuno.designsystem.components.molecules.MessageView
import com.gatuno.designsystem.components.molecules.OfflineEmptyView
import com.gatuno.features.bookrequests.ListActions
import com.gatuno.features.bookrequests.R
import com.gatuno.features.bookrequests.RequestsBody
import com.gatuno.features.bookrequests.loadFailedRes

/**
 * The view that stands in place of the requests and says why there are none (`REQ-C5`, `REQ-O1`). It is
 * a list of one page, so that a pull anywhere on it refreshes, and not only one on its text.
 */
@Composable
internal fun NoRequests(
    body: RequestsBody,
    actions: ListActions,
    modifier: Modifier = Modifier,
) {
    LazyColumn(modifier.fillMaxSize()) { item { Reason(body, actions, Modifier.fillParentMaxSize()) } }
}

@Composable
private fun Reason(
    body: RequestsBody,
    actions: ListActions,
    modifier: Modifier = Modifier,
) {
    when (body) {
        RequestsBody.Empty -> NothingAskedYet(actions.create, modifier)
        RequestsBody.NothingSaved ->
            OfflineEmptyView(stringResource(R.string.book_requests_nothing_saved), actions.retry, modifier)
        is RequestsBody.Failed -> LoadFailed(body.failure, actions, modifier)
        // The list draws these two itself.
        RequestsBody.Loading, RequestsBody.Listed -> Unit
    }
}

@Composable
private fun LoadFailed(
    failure: BookRequestFailure,
    actions: ListActions,
    modifier: Modifier = Modifier,
) {
    val message = stringResource(failure.loadFailedRes())
    if ((failure as? BookRequestFailure.Other)?.code is ErrorCode.Tls) {
        CertificateErrorView(message, actions.retry, actions.restart, modifier)
    } else {
        ErrorView(message, actions.retry, modifier)
    }
}

@Composable
private fun NothingAskedYet(
    onCreate: () -> Unit,
    modifier: Modifier = Modifier,
) {
    MessageView(
        icon = ShellIcons.Browse,
        text = stringResource(R.string.book_requests_empty),
        modifier = modifier,
        action = { AppButton(ButtonLabel(stringResource(R.string.book_requests_create_title)), onCreate) },
    )
}
