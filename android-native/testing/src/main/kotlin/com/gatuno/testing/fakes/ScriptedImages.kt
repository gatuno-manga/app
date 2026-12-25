package com.gatuno.testing.fakes

import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource
import java.io.File
import java.util.Base64

/** A PNG of one pixel. */
private const val PICTURE =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="

/**
 * Writes a picture that decodes, named [name], in [directory] (a `TemporaryFolder` of the test)
 * and answers the file: what the core stores for an image.
 */
fun pictureFile(
    directory: File,
    name: String = "picture",
): File = File(directory, name).apply { writeBytes(Base64.getDecoder().decode(PICTURE)) }

/**
 * A [FakeImages] whose path request a test answers, image by image. An answer returns the path
 * of a file (see [pictureFile]), throws an [ImageException], or suspends for as long as the
 * image should load. An image with no answer is a miss, so a screen whose images a test does not
 * care about draws their error tiles. A failed image is not asked for again, unless the test says
 * so with [askAgain].
 *
 * Give it to `FakeCore.images`. To draw a screen with it, wrap the screen in the
 * `ImagePathsProvider` of `:design-system`, over `imagePathsOf(core)`.
 */
class ScriptedImages : FakeImages() {
    private val answers = mutableMapOf<ImageResource, suspend () -> String>()
    private val calls = mutableListOf<ImageResource>()

    /** Every image whose path was asked, in order, one entry per call. */
    val asked: List<ImageResource>
        get() = synchronized(this) { calls.toList() }

    /** What the core says of a failed image: true makes it be asked for again. It may suspend. */
    @Volatile
    var askAgain: suspend (ImageResource) -> Boolean = { false }

    override suspend fun `mayAskAgain`(`resource`: ImageResource): Boolean = askAgain(`resource`)

    /** Makes [answer] the answer of every later path request for [resource]. */
    fun answer(
        resource: ImageResource,
        answer: suspend () -> String,
    ) {
        synchronized(this) { answers[resource] = answer }
    }

    override suspend fun `path`(`resource`: ImageResource): String {
        val answer =
            synchronized(this) {
                calls += `resource`
                answers[`resource`]
            }
        return answer?.invoke() ?: throw ImageException.Miss()
    }
}
