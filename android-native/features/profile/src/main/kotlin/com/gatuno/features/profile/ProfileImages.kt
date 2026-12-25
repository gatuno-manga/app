package com.gatuno.features.profile

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.util.Log
import androidx.core.content.FileProvider
import com.gatuno.core.ffi.ProfileImageLimits
import com.gatuno.core.ffi.ProfileUploadReason
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import kotlin.coroutines.CoroutineContext
import kotlin.time.Duration.Companion.days

private const val DIRECTORY = "profile-images"
private const val CAPTURE_PREFIX = "capture-"
private val AWAITED_FOR = 1.days
private const val LOG_TAG = "ProfileImages"

private fun isPhoto(name: String) = name.startsWith(CAPTURE_PREFIX)

/** Whether a page may still wait for this photo; no camera is in front for a day. */
private fun File.isAwaited(): Boolean =
    isPhoto(name) && System.currentTimeMillis() - lastModified() < AWAITED_FOR.inWholeMilliseconds

private fun newName() = "${UUID.randomUUID()}.jpg"

/** An image the person chose. */
internal sealed interface PickedImage {
    /** One of the gallery, at a content URI of another app. */
    data class Gallery(
        val uri: Uri,
    ) : PickedImage

    /** A photo the camera app wrote to the [CaptureTarget] of this name. */
    data class Capture(
        val name: String,
    ) : PickedImage
}

/** The file a camera app is asked to write to: its [name] here and the [uri] the app gets. */
internal class CaptureTarget(
    val name: String,
    val uri: Uri,
)

/**
 * The files of the profile page (#574): the photo the camera app writes and the reduced copy that
 * is uploaded, both in one subdirectory of the cache. Each file is deleted by who made it, on every
 * path; [clean] deletes what an ended process left. A photo has a name of its own kind, because the
 * process can end while the camera app is in front, and the page that waits for it may be built
 * after another one cleaned: every tab, and the settings hub in a wide window, can have a profile page.
 *
 * The file work runs in [io]; a test passes `EmptyCoroutineContext`.
 */
internal class ProfileImages(
    context: Context,
    private val io: CoroutineContext = Dispatchers.IO,
) {
    private val context = context.applicationContext
    private val directory by lazy { File(this.context.cacheDir, DIRECTORY) }

    /** Empties the directory, but for what a page of this process uses and a photo one may wait for. */
    suspend fun clean() =
        withContext(io) {
            val left = directory.listFiles().orEmpty().filterNot { it.name in InUse || it.isAwaited() }
            left.forEach { it.deleteRecursively() }
        }

    /** A new file for the camera app, or null when there is no room for one. */
    suspend fun captureTarget(): CaptureTarget? =
        withContext(io) {
            val name = CAPTURE_PREFIX + newName()
            try {
                directory.mkdirs()
                CaptureTarget(name, uriOf(name)).also { InUse += name }
            } catch (failure: IllegalArgumentException) {
                Log.w(LOG_TAG, "no file for the camera", failure)
                null
            }
        }

    /** Deletes a file, and takes the one of a photo back from the camera app. It runs to its end once called. */
    suspend fun delete(name: String) {
        try {
            withContext(NonCancellable + io) {
                if (isPhoto(name)) revoke(name)
                File(directory, name).delete()
            }
        } finally {
            InUse -= name
        }
    }

    /** The camera app has answered: it can no longer read the photo or write over it. */
    private fun revoke(name: String) =
        context.revokeUriPermission(
            uriOf(name),
            Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_READ_URI_PERMISSION,
        )

    private fun uriOf(name: String): Uri {
        val authority = context.packageName + ProfileImageProvider.AUTHORITY_SUFFIX
        return FileProvider.getUriForFile(context, authority, File(directory, name))
    }

    /**
     * Reduces [picked] to [limits] and hands [send] the JPEG, which is gone when this returns, fails
     * or is cancelled; the photo of a capture goes as soon as it was read. Answers why the image
     * cannot be sent, or what [send] answers.
     */
    suspend fun reduced(
        picked: PickedImage,
        limits: ProfileImageLimits,
        send: suspend (File) -> ProfileUploadReason?,
    ): ProfileUploadReason? {
        val copy = File(directory, newName()).also { InUse += it.name }
        return try {
            reduce(picked, copy, limits) ?: send(copy)
        } finally {
            delete(copy.name)
        }
    }

    private suspend fun reduce(
        picked: PickedImage,
        copy: File,
        limits: ProfileImageLimits,
    ): ProfileUploadReason? {
        val photo = (picked as? PickedImage.Capture)?.name
        if (photo != null) InUse += photo
        return try {
            withContext(io) {
                if (photo != null) revoke(photo)
                write(picked, copy, limits)
            }
        } finally {
            if (photo != null) delete(photo)
        }
    }

    private fun write(
        picked: PickedImage,
        copy: File,
        limits: ProfileImageLimits,
    ): ProfileUploadReason? =
        try {
            directory.mkdirs()
            when (picked) {
                is PickedImage.Capture -> reduceImage(sourceOf(File(directory, picked.name)), copy, limits)
                is PickedImage.Gallery -> fromGallery(picked.uri, copy, limits)
            }
        } catch (failure: IOException) {
            Log.w(LOG_TAG, "could not write the reduced image", failure)
            ProfileUploadReason.Unknown
        }

    /** Another app names the URI, so a path is refused: it could name a file of this app. */
    private fun fromGallery(
        uri: Uri,
        copy: File,
        limits: ProfileImageLimits,
    ): ProfileUploadReason? =
        if (uri.scheme == ContentResolver.SCHEME_CONTENT) {
            reduceImage(sourceOf(context.contentResolver, uri), copy, limits)
        } else {
            ProfileUploadReason.Unknown
        }

    private companion object {
        /** The files a page of this process works on; each tab can have its own profile page. */
        val InUse: MutableSet<String> = ConcurrentHashMap.newKeySet()
    }
}
