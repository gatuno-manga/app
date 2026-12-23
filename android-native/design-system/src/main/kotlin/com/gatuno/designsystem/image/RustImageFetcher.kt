package com.gatuno.designsystem.image

import coil3.ImageLoader
import coil3.decode.DataSource
import coil3.decode.ImageSource
import coil3.fetch.FetchResult
import coil3.fetch.Fetcher
import coil3.fetch.SourceFetchResult
import coil3.key.Keyer
import coil3.request.Options
import com.gatuno.core.ffi.ImageResource
import okio.BufferedSource
import okio.FileSystem
import okio.Path.Companion.toPath
import okio.buffer
import java.io.FileNotFoundException
import java.io.IOException

/** The file was gone both times the core answered with its path. */
internal class MissingImageFileException(
    path: String,
) : IOException("The image file is gone: $path")

/**
 * The Coil fetcher of an [ImageResource]: it asks [paths] for the file and hands that file, open,
 * to Coil's decoder. Kotlin opens no connection and no image bytes cross the FFI.
 *
 * It runs in the coroutine of the Coil request and starts none of its own, so cancelling the
 * request cancels the call to [paths].
 *
 * The miss-once rule (#331 decision 47) lives here and nowhere else: a file that is gone when it
 * is opened for decoding counts as a miss, and the path is asked for once more, which makes the
 * core download the image again. A file gone a second time fails the request. A failure that
 * [paths] throws is the core's answer and is never asked again.
 *
 * The decoder gets the open file and not its path, and that has a price. Coil picks its
 * `ImageDecoder` decoder (API 29 and later), which reads a file in place, only for a source that
 * has a path; for an open stream it falls back to `BitmapFactory` over the stream, and okio keeps
 * the bytes it has read in memory while the picture is decoded: at most the whole file, which the
 * core caps at 20 MiB, for the time of one decode. Handing the path would not be safe, even with
 * the file held open here: the decoder opens the path again, and an eviction between the two
 * removes the name while only our descriptor still reaches the bytes.
 */
internal class RustImageFetcher(
    private val resource: ImageResource,
    private val paths: ImagePaths,
    private val fileSystem: FileSystem,
) : Fetcher {
    override suspend fun fetch(): FetchResult {
        val file = open(paths.path(resource)) ?: again()
        return SourceFetchResult(ImageSource(file, fileSystem), mimeType = null, dataSource = DataSource.DISK)
    }

    /** The one refetch after a miss. */
    private suspend fun again(): BufferedSource {
        val path = paths.path(resource)
        return open(path) ?: throw MissingImageFileException(path)
    }

    /**
     * Opens the file for the decoder, or answers null when it is gone. Once it is open, an
     * eviction cannot take it from under the decoder.
     */
    private fun open(path: String): BufferedSource? =
        try {
            fileSystem.source(path.toPath()).buffer()
        } catch (_: FileNotFoundException) {
            null
        }

    /** Makes the fetcher of every [ImageResource] a request asks for. */
    class Factory(
        private val paths: ImagePaths,
    ) : Fetcher.Factory<ImageResource> {
        override fun create(
            data: ImageResource,
            options: Options,
            imageLoader: ImageLoader,
        ): Fetcher = RustImageFetcher(data, paths, options.fileSystem)
    }
}

/**
 * The memory cache key of an [ImageResource]: its kind, the book of a cover, and its source.
 *
 * The key does not name the server, because Kotlin does not know it, so the cache must not
 * outlive the server it was filled from. It does not: the cache is the one of the process's
 * image loader ([ProcessImageLoader]), it is in memory only, and a server change exits the
 * process before the new address is written (#331 decision 49, "Server change" in
 * `docs/architecture/README.md`). The first set-up of a server needs no restart and has nothing
 * to leak, because without a server every request is a miss and a failure is never cached.
 *
 * The source is part of the key, so a cover that moved is decoded again.
 */
internal object ImageResourceKeyer : Keyer<ImageResource> {
    override fun key(
        data: ImageResource,
        options: Options,
    ): String =
        when (data) {
            is ImageResource.Cover -> "cover:${data.bookId.value}:${data.source}"
            is ImageResource.Url -> "url:${data.source}"
        }
}
