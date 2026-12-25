package com.gatuno.features.profile

import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ProfileIdentity
import com.gatuno.core.ffi.ProfileImageKind.AVATAR
import com.gatuno.core.ffi.ProfileImageKind.BANNER
import com.gatuno.core.ffi.ProfileUploadFailure
import com.gatuno.core.ffi.ProfileUploadReason
import com.gatuno.core.ffi.ProfileUploadStart
import com.gatuno.core.ffi.ProfileUploadStatus
import com.gatuno.core.ids.UploadId
import com.gatuno.featureapi.route.ProfileRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.assertClosesItsHandles
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowLooper

private val none = emptyList<String>()

/** The rule of the picked file: it goes when the object is done with it, and not before. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ProfileViewModelTest {
    private val fixture = ProfileFixture()

    @Before
    fun forget() = forgetProviderDirectories()

    private fun model() =
        ProfileViewModel(fixture.core, screenInputsOf(ProfileRoute), fixture.pageImages()).also { idle() }

    private fun idle() = ShadowLooper.idleMainLooper()

    private fun shown(model: ProfileViewModel) = failureOf(model.state.value, model.work.value)

    private fun ProfileViewModel.pick(
        kind: com.gatuno.core.ffi.ProfileImageKind,
        name: String = "$kind.jpg",
    ) {
        upload(kind, PickedImage.Capture(picture(name).name))
        idle()
    }

    @Test
    fun `the directory is emptied when the screen object is created`() {
        picture("left.jpg")

        model()

        assertEquals(1, fixture.profile.screens.size)
        assertEquals(none, imageFiles())
    }

    @Test
    fun `another page that is built first leaves the photo a restored one waits for`() {
        val photo = picture("capture-1.jpg", width = 30).name
        model()
        val waiting = model()
        val screen = fixture.screen
        waiting.awaits(photo)
        fixture.acceptUploads()

        waiting.upload(BANNER, PickedImage.Capture(photo))
        idle()

        assertEquals(1, screen.script.commands.size)
        assertEquals(30 to 8, fixture.sent.single().size)
    }

    @Test
    fun `a page that appears beside the one behind the camera leaves its photo, however old`() {
        val waiting = model()
        val target = checkNotNull(runBlocking { waiting.captureTarget() })
        picture(target.name).setLastModified(0)

        model()

        assertEquals(listOf(target.name), imageFiles())
        waiting.discard(target.name)
        idle()
        assertEquals(none, imageFiles())
    }

    @Test
    fun `the photo goes when the session ends behind the camera, also for a page restored after it`() {
        val waiting = model()
        val target = checkNotNull(runBlocking { waiting.captureTarget() })
        picture(target.name)
        fixture.change { copy(identity = ProfileIdentity.Guest) }
        idle()
        assertEquals(none, imageFiles())

        waiting.awaits(picture("capture-2.jpg").name)
        idle()
        assertEquals(none, imageFiles())
    }

    @Test
    fun `the file stays until the upload of its id ended, whatever the status says`() {
        val model = model()
        fixture.acceptUploads()
        model.pick(AVATAR)
        val file = fixture.sent.single().file
        assertTrue(file.exists())

        // The end of an older upload, and a status that is idle too early.
        fixture.change { copy(avatarEnded = UploadId(0u), avatarUpload = ProfileUploadStatus.IDLE) }
        // The other image has ids of the same count.
        fixture.change { copy(bannerEnded = UploadId(1u)) }
        idle()
        assertTrue(file.exists())
        assertTrue(isUploading(model.state.value, model.work.value, AVATAR))

        // The stream skipped the end of this one and tells a later one.
        fixture.change { copy(avatarEnded = UploadId(2u)) }
        idle()
        assertFalse(file.exists())
        assertFalse(isUploading(model.state.value, model.work.value, AVATAR))
        assertClosesItsHandles(model, fixture.screen.script)
    }

    @Test
    fun `an ignored and a refused upload leave no file`() {
        val model = model()
        fixture.screen.script.answer("upload") { ProfileUploadStart.Ignored }
        model.pick(AVATAR)
        assertEquals(1, fixture.screen.script.commands.size)
        assertEquals(none, imageFiles())
        assertNull(shown(model))

        fixture.screen.script.answer("upload") { throw ErrorCode.ChangingServer() }
        model.pick(BANNER)
        assertEquals(none, imageFiles())
        assertEquals(ProfileUploadFailure(BANNER, ProfileUploadReason.Unknown), shown(model))
    }

    @Test
    fun `leaving the page during an upload deletes its file and closes the object`() {
        val model = model()
        fixture.acceptUploads()
        model.pick(AVATAR)
        model.pick(BANNER)
        assertEquals(2, imageFiles().size)

        assertClosesItsHandles(model, fixture.screen.script)

        assertEquals(none, imageFiles())
    }

    @Test
    fun `both images upload at once, and a second one of a kind is not taken`() {
        val model = model()
        fixture.acceptUploads()
        model.pick(AVATAR)
        model.pick(BANNER)
        model.pick(AVATAR, "second.jpg")

        assertEquals(listOf(AVATAR, BANNER), fixture.sent.map { it.kind })
        assertFalse("second.jpg" in imageFiles())

        fixture.change { copy(bannerEnded = UploadId(2u), bannerUpload = ProfileUploadStatus.IDLE) }
        idle()
        assertTrue(isUploading(model.state.value, model.work.value, AVATAR))
        assertFalse(isUploading(model.state.value, model.work.value, BANNER))
        assertEquals(
            listOf(
                fixture.sent
                    .first()
                    .file.name,
            ),
            imageFiles(),
        )
    }

    @Test
    fun `an image that cannot be read fails here, and the next pick takes the message away`() {
        val model = model()
        picture("broken.jpg").writeText("no image")
        model.upload(BANNER, PickedImage.Capture("broken.jpg"))
        idle()

        assertTrue(
            fixture.screen.script.commands
                .isEmpty(),
        )
        assertEquals(ProfileUploadFailure(BANNER, ProfileUploadReason.UnsupportedType), shown(model))
        assertEquals(none, imageFiles())

        fixture.acceptUploads()
        model.pick(AVATAR)
        assertNull(shown(model))
    }

    @Test
    fun `the failure of the object shows until the next pick, and again when it repeats`() {
        val model = model()
        fixture.acceptUploads()
        val offline = ProfileUploadFailure(AVATAR, ProfileUploadReason.Network)
        fixture.change { copy(failure = offline) }
        idle()
        assertEquals(offline, shown(model))

        val answer = ProfileWork().started(AVATAR, offline)
        assertNull(failureOf(model.state.value, answer))

        model.pick(AVATAR)
        assertNull(shown(model))
        fixture.change { copy(failure = offline, avatarEnded = UploadId(1u), avatarUpload = ProfileUploadStatus.IDLE) }
        idle()
        assertEquals(offline, shown(model))
    }

    @Test
    fun `an upload that fails takes the place of an older failure of the page, and a good one does not`() {
        val broken = ProfileUploadFailure(BANNER, ProfileUploadReason.UnsupportedType)
        val forbidden = ProfileUploadFailure(AVATAR, ProfileUploadReason.Forbidden)
        val work = ProfileWork(busy = setOf(AVATAR), failure = broken)

        assertNull(work.ended(AVATAR, null, forbidden).failure)
        assertEquals(broken, work.ended(AVATAR, null, null).failure)
    }

    @Test
    fun `a double tap signs out once, and it can be asked again after a refusal`() {
        val model = model()
        val gate = CompletableDeferred<Unit>()
        fixture.app.gate = { gate.await() }

        model.signOut()
        model.signOut()
        idle()
        assertEquals(1, fixture.app.script.commands.size)
        assertEquals(SignOutActivity.Running, model.work.value.signOut)

        gate.complete(Unit)
        idle()
        assertEquals(SignOutActivity.Idle, model.work.value.signOut)

        fixture.app.script.answer("signOut") { throw ErrorCode.ChangingServer() }
        model.signOut()
        idle()
        assertEquals(SignOutActivity.Idle, model.work.value.signOut)
        assertEquals(2, fixture.app.script.commands.size)
    }
}
