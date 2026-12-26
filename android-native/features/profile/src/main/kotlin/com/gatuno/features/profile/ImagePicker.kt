package com.gatuno.features.profile

import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.core.net.toUri
import com.gatuno.core.ffi.ProfileImageKind
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import java.io.Serializable

/** Where a new image comes from. */
internal enum class ImageSource {
    Gallery,
    Camera,
}

/**
 * The image another app was opened for, and the file of the photo when that is the camera. [arrived] is
 * the answer, as text: the URI of the gallery or that file.
 */
internal data class PendingPick(
    val kind: ProfileImageKind,
    val capture: String? = null,
    val arrived: String? = null,
) : Serializable {
    private companion object {
        const val serialVersionUID = 1L
    }
}

/**
 * What the page waits for while another app is in front. It is saved with the back-stack entry, so
 * the result that comes after a rotation or the end of the process still knows what it is for.
 */
@Stable
internal class PendingPicks(
    initial: PendingPick? = null,
) {
    var current: PendingPick? by mutableStateOf(initial)

    /** The pick a result answers; a second result finds none. */
    fun take(): PendingPick? = current.also { current = null }

    companion object {
        val Saver: Saver<PendingPicks, PendingPick> = Saver(save = { it.current }, restore = ::PendingPicks)
    }
}

@Composable
internal fun rememberPendingPicks(): PendingPicks = rememberSaveable(saver = PendingPicks.Saver) { PendingPicks() }

/** Who takes what the two apps answer: the ViewModel of the page. */
internal interface ImageIntake {
    /** Reduces [picked] and uploads it as the new [kind]. */
    fun upload(
        kind: ProfileImageKind,
        picked: PickedImage,
    )

    /** A new file for the camera app; null when none can be made. */
    suspend fun captureTarget(): CaptureTarget?

    /** A restored page still waits for the photo [name]. */
    fun awaits(name: String)

    /** Deletes the file of a capture nothing came of. */
    fun discard(name: String)

    /** The device could not open an app to pick a [kind] with. */
    fun nothingOpened(kind: ProfileImageKind)
}

/** Opens the gallery or the camera for an image, and hands [intake] what comes back (`USER-C7`). */
@Stable
internal class ImagePicker(
    private val intake: ImageIntake,
    private val pending: PendingPicks,
    private val scope: CoroutineScope,
) {
    val results = ImageResults(picked = ::picked, captured = { saved -> if (saved) photographed() else cancelled() })

    /** Set by the page once the launcher over [results] exists. */
    lateinit var launcher: ImageLauncher

    fun open(
        kind: ProfileImageKind,
        source: ImageSource,
    ) {
        pending.take()?.capture?.let(intake::discard)
        when (source) {
            ImageSource.Gallery -> start(PendingPick(kind)) { openGallery() }
            ImageSource.Camera -> openCamera(kind)
        }
    }

    private fun openCamera(kind: ProfileImageKind) {
        scope.launch {
            val target = intake.captureTarget()
            if (target == null) {
                intake.nothingOpened(kind)
            } else {
                start(PendingPick(kind, target.name)) { openCamera(target.uri) }
            }
        }
    }

    private fun start(
        pick: PendingPick,
        launch: ImageLauncher.() -> Boolean,
    ) {
        pending.current = pick
        if (!launcher.launch()) {
            pending.take()
            intake.nothingOpened(pick.kind)
        }
    }

    private fun picked(uri: Uri?) = arrived(uri?.toString())

    private fun photographed() = arrived(pending.current?.capture)

    /** Only keeps the answer: it comes before the app is shown again, and the app may be locked by then. */
    private fun arrived(image: String?) {
        pending.current = if (image == null) null else pending.current?.copy(arrived = image)
    }

    /** Uploads the image that arrived, once the page is shown. */
    fun uploadArrived() {
        val image = pending.current?.arrived ?: return
        val pick = pending.take() ?: return
        val picked = if (pick.capture == null) PickedImage.Gallery(image.toUri()) else PickedImage.Capture(image)
        intake.upload(pick.kind, picked)
    }

    /** Some camera apps write the file before the person cancels. */
    private fun cancelled() {
        pending.take()?.capture?.let(intake::discard)
    }
}

@Composable
internal fun rememberImagePicker(
    intake: ImageIntake,
    pending: PendingPicks,
    launchers: ImageLaunchers,
): ImagePicker {
    val scope = rememberCoroutineScope()
    val picker = remember(intake, pending, scope) { ImagePicker(intake, pending, scope) }
    picker.launcher = launchers.remembered(picker.results)
    // After the launcher, which hands over at once a result that is there already.
    LaunchedEffect(intake, pending) { pending.current?.capture?.let(intake::awaits) }
    LaunchedEffect(picker, pending.current?.arrived) { picker.uploadArrived() }
    return picker
}
