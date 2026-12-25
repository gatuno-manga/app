package com.gatuno.features.profile

import com.gatuno.core.ffi.ProfileImageKind
import com.gatuno.core.ffi.ProfileState
import com.gatuno.core.ffi.ProfileUploadFailure
import com.gatuno.core.ffi.ProfileUploadReason
import com.gatuno.core.ffi.ProfileUploadStatus

/** Whether the sign-out command runs. */
internal enum class SignOutActivity {
    Idle,
    Running,
}

/**
 * What the page itself does, beside the state of the screen object: an image is busy from the pick,
 * so also while it is reduced, and one that cannot be reduced fails here, as an upload does.
 *
 * [failure] is of an image that never reached the object. [answered] is the failure the object still
 * shows although a newer image was picked since: the object forgets it when that upload starts.
 * [picks] counts the images, so that two equal failures of two of them can be told apart.
 */
internal data class ProfileWork(
    val busy: Set<ProfileImageKind> = emptySet(),
    val failure: ProfileUploadFailure? = null,
    val answered: ProfileUploadFailure? = null,
    val signOut: SignOutActivity = SignOutActivity.Idle,
    val picks: Int = 0,
) {
    /** An image of [kind] was picked while the object showed [shown]. */
    fun started(
        kind: ProfileImageKind,
        shown: ProfileUploadFailure?,
    ) = copy(busy = busy + kind, failure = null, answered = shown, picks = picks + 1)

    /** The image of [kind] is done with: it failed here for [reason], or the object, now showing [shown], ended it. */
    fun ended(
        kind: ProfileImageKind,
        reason: ProfileUploadReason?,
        shown: ProfileUploadFailure?,
    ): ProfileWork {
        val own = reason?.let { ProfileUploadFailure(kind, it) }
        val earlier = failure.takeUnless { shown?.kind == kind }
        return copy(busy = busy - kind, failure = own ?: earlier, answered = null)
    }
}

/** The failure to show: the latest one, until the next image is picked (`USER-C11`). */
internal fun failureOf(
    state: ProfileState,
    work: ProfileWork,
): ProfileUploadFailure? = work.failure ?: state.failure?.takeIf { it != work.answered }

/** Whether a new image of [kind] is on its way (`USER-C12`). */
internal fun isUploading(
    state: ProfileState,
    work: ProfileWork,
    kind: ProfileImageKind,
): Boolean {
    val status = if (kind == ProfileImageKind.AVATAR) state.avatarUpload else state.bannerUpload
    return kind in work.busy || status == ProfileUploadStatus.UPLOADING
}
