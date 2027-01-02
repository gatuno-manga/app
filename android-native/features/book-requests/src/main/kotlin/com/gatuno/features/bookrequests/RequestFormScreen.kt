package com.gatuno.features.bookrequests

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.withResumed
import com.gatuno.core.ffi.BookRequestField
import com.gatuno.core.ffi.BookRequestFormStage
import com.gatuno.core.ffi.BookRequestFormState
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.RequestFormRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.bookrequests.components.organisms.RequestForm
import com.gatuno.features.bookrequests.components.templates.RequestsBar
import com.gatuno.features.bookrequests.components.templates.RequestsPage

/** The request form of a destination: the ViewModel of its back-stack entry and the page. */
@Composable
internal fun RequestFormScreen(
    context: ScreenContext,
    sent: RequestSent,
) {
    val viewModel = screenViewModel<RequestFormRoute, RequestFormViewModel>(context.core, ::RequestFormViewModel)
    val state by viewModel.state.collectAsState()
    val inputs = rememberRequestInputs()
    val actions = remember(viewModel) { FormActions(viewModel::type, viewModel::submit) }
    KeepTheCoreInStep(state, inputs, actions)
    LeaveWhenSent(state) {
        sent.tell()
        context.navigator.back()
    }
    RequestFormPage(state, inputs, actions, context.navigator::back)
}

@Composable
private fun RequestFormPage(
    state: BookRequestFormState,
    inputs: RequestInputs,
    actions: FormActions,
    back: () -> Unit,
    modifier: Modifier = Modifier,
) {
    RequestsPage(
        bar = RequestsBar(stringResource(R.string.book_requests_create_title), back),
        notices = remember { SnackbarHostState() },
        modifier = modifier,
    ) {
        RequestForm(state, inputs, actions)
    }
}

/**
 * Tells the core what the fields hold whenever it takes input: after process death its form is empty
 * and the fields are not, and it takes no letter typed just as the request goes out.
 */
@Composable
private fun KeepTheCoreInStep(
    state: BookRequestFormState,
    inputs: RequestInputs,
    actions: FormActions,
) {
    val editable = state.takesInput
    LaunchedEffect(inputs, actions, editable) {
        if (editable) BookRequestField.entries.forEach { actions.type(it, inputs[it].text) }
    }
}

/** Whether the fields can change: not while the request is sent, nor after. */
internal val BookRequestFormState.takesInput: Boolean
    get() = stage == BookRequestFormStage.NOT_READY || stage == BookRequestFormStage.READY

/**
 * Calls [onLeave] once the server created the request (`REQ-C7`). Only the page in front leaves: one
 * the user is already leaving would take the list under it away too.
 */
@Composable
private fun LeaveWhenSent(
    state: BookRequestFormState,
    onLeave: () -> Unit,
) {
    val leave by rememberUpdatedState(onLeave)
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val sent = state.stage == BookRequestFormStage.SENT
    LaunchedEffect(lifecycle, sent) {
        if (sent) lifecycle.withResumed { leave() }
    }
}
