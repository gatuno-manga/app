package com.gatuno.features.profile

import android.net.Uri
import com.gatuno.core.ffi.ProfileImageKind
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** An answer of another app is kept and not used: the app may be locked when it comes (#431). */
@RunWith(RobolectricTestRunner::class)
class ImagePickerTest {
    private class Intake : ImageIntake {
        val uploads = mutableListOf<Pair<ProfileImageKind, PickedImage>>()
        val discarded = mutableListOf<String>()

        override fun upload(
            kind: ProfileImageKind,
            picked: PickedImage,
        ) {
            uploads += kind to picked
        }

        override suspend fun captureTarget(): CaptureTarget? = null

        override fun awaits(name: String) = Unit

        override fun discard(name: String) {
            discarded += name
        }

        override fun nothingOpened(kind: ProfileImageKind) = Unit
    }

    private val intake = Intake()
    private val image = Uri.parse("content://gallery/1")

    private fun picker(waiting: PendingPick) =
        ImagePicker(intake, PendingPicks(waiting), CoroutineScope(Dispatchers.Unconfined))

    private fun assertUploadedOnlyWhenAsked(
        picker: ImagePicker,
        expected: PickedImage,
    ) {
        assertEquals("used as it arrived", 0, intake.uploads.size)
        picker.uploadArrived()
        picker.uploadArrived()
        assertEquals(listOf(ProfileImageKind.AVATAR to expected), intake.uploads)
        assertEquals(emptyList<String>(), intake.discarded)
    }

    @Test
    fun `an image of the gallery waits for the page`() {
        val picker = picker(PendingPick(ProfileImageKind.AVATAR))
        picker.results.picked(image)
        assertUploadedOnlyWhenAsked(picker, PickedImage.Gallery(image))
    }

    @Test
    fun `a photo waits for the page`() {
        val picker = picker(PendingPick(ProfileImageKind.AVATAR, capture = "photo.jpg"))
        picker.results.captured(true)
        assertUploadedOnlyWhenAsked(picker, PickedImage.Capture("photo.jpg"))
    }
}
