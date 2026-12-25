package com.gatuno.features.profile

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.TakePicture
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember

/** Opens the two apps an image comes from. Each answers whether the device has one to open. */
internal interface ImageLauncher {
    fun openGallery(): Boolean

    fun openCamera(target: Uri): Boolean
}

/** What the two apps answer: the image of the gallery, or null, and whether a photo was taken. */
@Stable
internal class ImageResults(
    val picked: (Uri?) -> Unit,
    val captured: (Boolean) -> Unit,
)

/** Makes the [ImageLauncher] of a page; a test gives the page one of its own. */
internal fun interface ImageLaunchers {
    @Composable
    fun remembered(results: ImageResults): ImageLauncher
}

/**
 * The photo picker of the system and the camera app, over activity results: a result finds its page
 * again after a rotation and after the process ended.
 */
internal val SystemImageLaunchers =
    ImageLaunchers { results ->
        val gallery = rememberLauncherForActivityResult(PickVisualMedia(), results.picked)
        val camera = rememberLauncherForActivityResult(CapturePhoto(), results.captured)
        remember(gallery, camera) { SystemImageLauncher(gallery, camera) }
    }

private class SystemImageLauncher(
    private val gallery: ActivityResultLauncher<PickVisualMediaRequest>,
    private val camera: ActivityResultLauncher<Uri>,
) : ImageLauncher {
    override fun openGallery() = opens { gallery.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly)) }

    override fun openCamera(target: Uri) = opens { camera.launch(target) }

    private fun opens(launch: () -> Unit): Boolean =
        try {
            launch()
            true
        } catch (_: ActivityNotFoundException) {
            false
        } catch (_: SecurityException) {
            // The camera app of a profile that forbids it.
            false
        }
}

/** [TakePicture] that grants its one URI itself: the system stops doing it for apps that target 37. */
internal class CapturePhoto : TakePicture() {
    override fun createIntent(
        context: Context,
        input: Uri,
    ): Intent =
        super.createIntent(context, input).apply {
            clipData = ClipData.newRawUri(null, input)
            addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
}
