package com.gatuno.features.profile

import androidx.lifecycle.viewModelScope
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ProfileIdentity
import com.gatuno.core.ffi.ProfileImageKind
import com.gatuno.core.ffi.ProfileScreen
import com.gatuno.core.ffi.ProfileState
import com.gatuno.core.ffi.ProfileStateListener
import com.gatuno.core.ffi.ProfileUploadReason
import com.gatuno.core.ffi.ProfileUploadStart
import com.gatuno.core.ids.UploadId
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.ProfileRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.io.File

/**
 * The ViewModel of the profile page. The object of #416 owns the profile and the uploads; this
 * bridges its state, reduces a picked image before it is sent, and keeps the rule of its file: it
 * goes when the object did not take it, when the upload it became ended, or with this ViewModel.
 *
 * Nothing here logs a state: its `toString()` prints the name and the email.
 */
internal class ProfileViewModel(
    core: Core,
    inputs: ScreenInputs<ProfileRoute>,
    private val images: ProfileImages,
) : ScreenViewModel<ProfileRoute>(core, inputs),
    ImageIntake {
    private val screen =
        handle(create = { core.profile().open() }, current = { it.state() }, updates = { it.states() })
    private val doing = MutableStateFlow(ProfileWork())

    /** Before any file of this page: what an ended process left goes first. */
    private val cleaning = viewModelScope.launch { images.clean() }

    /** The photo the camera app is taking. */
    private var awaited: String? = null

    init {
        // The page goes with the session, and the photo nobody will use with it.
        viewModelScope.launch {
            screen.state.first { it.identity == ProfileIdentity.Guest }
            awaited?.let { images.delete(it) }
        }
    }

    val state: StateFlow<ProfileState> = screen.state

    val work: StateFlow<ProfileWork> = doing.asStateFlow()

    /** One at a time of each kind (`USER-C8`, `USER-C12`). */
    override fun upload(
        kind: ProfileImageKind,
        picked: PickedImage,
    ) {
        awaited = null
        if (kind in doing.value.busy) {
            (picked as? PickedImage.Capture)?.let { discard(it.name) }
            return
        }
        doing.update { it.started(kind, state.value.failure) }
        screen.command { target ->
            val reason = send(target, kind, picked)
            doing.update { it.ended(kind, reason, state.value.failure) }
        }
    }

    override suspend fun captureTarget(): CaptureTarget? {
        cleaning.join()
        return images.captureTarget()?.also { awaits(it.name) }
    }

    override fun awaits(name: String) {
        awaited = name
        if (state.value.identity == ProfileIdentity.Guest) discard(name)
    }

    override fun discard(name: String) {
        viewModelScope.launch { images.delete(name) }
    }

    /** It fails as an image that cannot be read does. */
    override fun nothingOpened(kind: ProfileImageKind) {
        val shown = state.value.failure
        doing.update { it.started(kind, shown).ended(kind, ProfileUploadReason.Unknown, null) }
    }

    /**
     * Signs out (#555). A second tap does nothing while it runs, and none of its results is shown:
     * the user is signed out in memory in each case. The shell leaves the page.
     */
    fun signOut() {
        if (doing.value.signOut == SignOutActivity.Running) return
        doing.update { it.copy(signOut = SignOutActivity.Running) }
        command {
            try {
                core.app().signOut()
            } finally {
                doing.update { it.copy(signOut = SignOutActivity.Idle) }
            }
        }
    }

    /** Answers why the image was not sent; the object tells how an upload it took ended. */
    private suspend fun send(
        target: ProfileScreen,
        kind: ProfileImageKind,
        picked: PickedImage,
    ): ProfileUploadReason? {
        cleaning.join()
        val limits = state.value.let { if (kind == ProfileImageKind.AVATAR) it.avatarLimits else it.bannerLimits }
        return try {
            images.reduced(picked, limits) { file -> target.uploadToEnd(kind, file) }
        } catch (_: ErrorCode) {
            ProfileUploadReason.Unknown
        }
    }

    /** Returns when the object no longer needs [file]. */
    private suspend fun ProfileScreen.uploadToEnd(
        kind: ProfileImageKind,
        file: File,
    ): ProfileUploadReason? {
        val start = upload(kind, file.path)
        if (start is ProfileUploadStart.Started) state.first { it.hasEnded(kind, start.uploadId) }
        return null
    }
}

/** By the id, not by the status: the stream can skip a status, and the first one it tells can be old. */
private fun ProfileState.hasEnded(
    kind: ProfileImageKind,
    upload: UploadId,
): Boolean {
    val last = if (kind == ProfileImageKind.AVATAR) avatarEnded else bannerEnded
    return last != null && last.value >= upload.value
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun ProfileScreen.states(): Flow<ProfileState> = watchFlow { sink -> subscribeState(ProfileStateRelay(sink)) }

private class ProfileStateRelay(
    private val sink: WatchSink<ProfileState>,
) : ProfileStateListener {
    override fun value(state: ProfileState) = sink.value(state)

    override fun closed() = sink.closed()
}
