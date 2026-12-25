package com.gatuno.features.profile

import android.content.ContentResolver
import android.content.Context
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

private const val DIRECTORY = "profile-images"
private const val LOG_TAG = "ProfileImages"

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
 * path; [clean] deletes what an ended process left. [kept] is the photo a restored page still waits
 * for: the process can end while the camera app is in front, and the result comes after.
 *
 * The file work runs in [io]; a test passes `EmptyCoroutineContext`.
 */
internal class ProfileImages(
    context: Context,
    private val kept: String? = null,
    private val io: CoroutineContext = Dispatchers.IO,
) {
    private val context = context.applicationContext
    private val directory by lazy { File(this.context.cacheDir, DIRECTORY) }

    /** Empties the directory, but for [kept] and for what another profile page is uploading. */
    suspend fun clean() =
        withContext(io) {
            val left = directory.listFiles().orEmpty().filter { it.name != kept && it.name !in InUse }
            left.forEach { it.deleteRecursively() }
        }

    /** A new file for the camera app, or null when there is no room for one. */
    suspend fun captureTarget(): CaptureTarget? =
        withContext(io) {
            val file = File(directory, newName())
            try {
                directory.mkdirs()
                val authority = context.packageName + ProfileImageProvider.AUTHORITY_SUFFIX
                CaptureTarget(file.name, FileProvider.getUriForFile(context, authority, file))
            } catch (failure: IllegalArgumentException) {
                Log.w(LOG_TAG, "no file for the camera", failure)
                null
            }
        }

    /** Deletes the file of a capture that was cancelled. It runs to its end once called. */
    suspend fun delete(name: String) {
        withContext(NonCancellable + io) { File(directory, name).delete() }
        InUse -= name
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
            withContext(io) { write(picked, copy, limits) }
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

    private fun newName() = "${UUID.randomUUID()}.jpg"

    private companion object {
        /** The files a page of this process works on; each tab can have its own profile page. */
        val InUse: MutableSet<String> = ConcurrentHashMap.newKeySet()
    }
}
