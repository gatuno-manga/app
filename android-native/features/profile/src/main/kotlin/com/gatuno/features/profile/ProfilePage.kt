package com.gatuno.features.profile

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.ProfileImageKind
import com.gatuno.core.ffi.ProfileState
import com.gatuno.core.ffi.ProfileUploadFailure
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.AppOutlinedButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.molecules.FormMessage
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.ProfileRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.profile.components.organisms.ImageSourceSheet
import com.gatuno.features.profile.components.organisms.ProfileHeader
import com.gatuno.features.profile.components.templates.ProfileFrame
import com.gatuno.designsystem.R as DesignR

/** The profile page of a destination: the ViewModel of its back-stack entry and the page. */
@Composable
internal fun ProfilePage(
    context: ScreenContext,
    device: ProfileDevice = remember { ProfileDevice() },
) {
    val app = LocalContext.current.applicationContext
    val pending = rememberPendingPicks()
    val viewModel =
        screenViewModel<ProfileRoute, ProfileViewModel>(context.core) { core, inputs ->
            ProfileViewModel(core, inputs, device.images(app))
        }
    val picker = rememberImagePicker(viewModel, pending, device.launchers)
    val state by viewModel.state.collectAsState()
    val work by viewModel.work.collectAsState()
    ProfileFrame(context.pane, context.navigator::back) {
        ProfileContent(state, work, picker::open, viewModel::signOut)
    }
}

/** The page inside its frame, over plain data. */
@Composable
private fun ProfileContent(
    state: ProfileState,
    work: ProfileWork,
    onPick: (ProfileImageKind, ImageSource) -> Unit,
    onSignOut: () -> Unit,
) {
    var editing by rememberSaveable { mutableStateOf<ProfileImageKind?>(null) }
    ProfileHeader(state, work, onEdit = { editing = it })
    // A pick that fails as the one before is news too: it is scrolled to and announced again.
    failureOf(state, work)?.let { key(work.picks) { UploadFailure(it) } }
    AppOutlinedButton(
        label = ButtonLabel(stringResource(DesignR.string.common_logout)),
        onClick = onSignOut,
        modifier = Modifier.fillMaxWidth(),
        tone = AppOutlinedButtonTone.Danger,
        state = if (work.signOut == SignOutActivity.Running) ButtonState.Loading else ButtonState.Enabled,
    )
    editing?.let { kind ->
        ImageSourceSheet(
            kind = kind,
            onChoose = { source ->
                // Read again: a second tap before the sheet is gone opens nothing.
                if (editing != null) onPick(kind, source)
                editing = null
            },
            onDismiss = { editing = null },
        )
    }
}

/** The message of a failure, scrolled to: in a short window it is below the fold. */
@Composable
private fun UploadFailure(failure: ProfileUploadFailure) {
    val requester = remember { BringIntoViewRequester() }
    LaunchedEffect(failure) { requester.bringIntoView() }
    FormMessage(
        text = failureMessage(failure.reason),
        modifier = Modifier.bringIntoViewRequester(requester),
        kind = failure.reason.messageKind(),
    )
}
