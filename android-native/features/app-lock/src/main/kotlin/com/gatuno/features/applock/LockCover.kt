package com.gatuno.features.applock

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.gatuno.core.ffi.Core
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.featureapi.route.AppLockRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.applock.components.molecules.LockHeader
import com.gatuno.features.applock.components.molecules.LockMessage
import com.gatuno.features.applock.components.organisms.LockActions
import com.gatuno.features.applock.components.organisms.ResetDialog

/** The column is 480 dp at most, side padding included, as on the welcome screen (#428). */
private val ColumnMaxWidth = 480.dp

/** The lock cover the shell draws over the app while it is locked (`LOCK-C6`). */
@Composable
internal fun LockCover(core: Core) {
    val viewModel = screenViewModel<AppLockRoute, LockCoverViewModel>(core, ::LockCoverViewModel)
    val state by viewModel.state.collectAsState()
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(viewModel, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { viewModel.whileResumed() }
    }
    val callbacks = remember(viewModel) { LockCallbacks(viewModel::unlock, viewModel::askReset) }
    LockCoverPage(state, callbacks)
    if (state.reset == ResetOffer.Confirming) {
        ResetDialog(onConfirm = viewModel::confirmReset, onCancel = viewModel::cancelReset)
    }
}

/** The cover over plain state: one centred column that scrolls when a large font needs it. */
@Composable
internal fun LockCoverPage(
    state: LockCoverState,
    callbacks: LockCallbacks,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier =
            modifier
                .fillMaxSize()
                .background(MaterialTheme.colorScheme.background)
                .windowInsetsPadding(WindowInsets.safeDrawing),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier =
                Modifier
                    .widthIn(max = ColumnMaxWidth)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(GatunoSpacing.x2l),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
        ) {
            LockHeader(state.proof)
            state.message?.let { LockMessage(it) }
            LockActions(state, callbacks)
        }
    }
}
