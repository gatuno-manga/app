package com.gatuno.testing.fakes

import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.ProfileEditing
import com.gatuno.core.ffi.ProfileIdentity
import com.gatuno.core.ffi.ProfileImageKind
import com.gatuno.core.ffi.ProfileImageLimits
import com.gatuno.core.ffi.ProfileScreen
import com.gatuno.core.ffi.ProfileState
import com.gatuno.core.ffi.ProfileStateListener
import com.gatuno.core.ffi.ProfileUploadStart
import com.gatuno.core.ffi.ProfileUploadStatus
import com.gatuno.core.ffi.Subscription

/** The state of a profile page with nothing uploading, over [identity]. */
fun idleProfile(identity: ProfileIdentity = ProfileIdentity.Loading) =
    ProfileState(
        identity = identity,
        editing =
            if (identity == ProfileIdentity.Guest) ProfileEditing.UNAVAILABLE else ProfileEditing.AVAILABLE,
        avatarUpload = ProfileUploadStatus.IDLE,
        bannerUpload = ProfileUploadStatus.IDLE,
        avatarEnded = null,
        bannerEnded = null,
        failure = null,
        avatarLimits = ProfileImageLimits(maxWidth = 1024u, jpegQuality = 85u),
        bannerLimits = ProfileImageLimits(maxWidth = 2048u, jpegQuality = 85u),
    )

/**
 * A [ProfileScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#574).
 * An `upload` needs a script: `script.answer("upload") { ProfileUploadStart.Ignored }`.
 */
open class FakeProfileScreen(
    first: ProfileState = idleProfile(),
) : ProfileScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): ProfileState = script.state

    override fun subscribeState(listener: ProfileStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun upload(
        kind: ProfileImageKind,
        path: String,
    ): ProfileUploadStart = script.command("upload", kind, path)

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/** A `Profile` that answers a new fake screen for each call, kept in order. */
open class FakeProfileObject(
    private val first: () -> ProfileState = { idleProfile() },
) : FakeProfile() {
    private val opened = mutableListOf<FakeProfileScreen>()

    val screens: List<FakeProfileScreen> get() = synchronized(this) { opened.toList() }

    override fun open(): ProfileScreen = synchronized(this) { FakeProfileScreen(first()).also { opened += it } }
}
