package com.gatuno.designsystem.image

import com.gatuno.core.ffi.BookId
import com.gatuno.core.ffi.ImageResource
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred

/** The cover every image test asks for. */
internal val COVER = ImageResource.Cover(BookId("0190a6c5-6f2a-7d3b-9c44-2f3a1b5e7d10"), "/covers/one.jpg")

/**
 * An [ImagePaths] that answers its calls with [answers], in order: each one answers a path,
 * throws, or suspends. A call past the last answer fails. [asked] lists what was asked.
 * A failed image waits in [mayAskAgain], which [waiting] counts, until the test calls [reconnect].
 */
internal class ScriptedImagePaths(
    private vararg val answers: suspend () -> String,
) : ImagePaths {
    val asked = mutableListOf<ImageResource>()

    /** The images that wait to be asked for again. */
    val waiting = mutableListOf<ImageResource>()
    private var reconnection = CompletableDeferred<Boolean>()

    override suspend fun path(resource: ImageResource): String {
        asked += resource
        check(asked.size <= answers.size) { "path was asked ${asked.size} times, ${answers.size} expected" }
        return answers[asked.size - 1]()
    }

    override suspend fun mayAskAgain(resource: ImageResource): Boolean {
        waiting += resource
        try {
            return reconnection.await()
        } finally {
            waiting -= resource
        }
    }

    /** Tells every image that waits that it may be asked for again. */
    fun reconnect() {
        told().complete(true)
    }

    /** Tells every image that waits that it is not asked for again. */
    fun giveUp() {
        told().complete(false)
    }

    /** What those who wait now are told by; whoever waits later waits for the next one. */
    private fun told() = reconnection.also { reconnection = CompletableDeferred() }
}

/**
 * An answer that waits: the path request suspends in [await] until the caller is cancelled, which
 * sets [cancelled], or until the test calls [release]. A test releases it in a `finally`, so a
 * call that cancellation did not reach still ends and the test fails instead of waiting.
 */
internal class WaitingAnswer {
    private val path = CompletableDeferred<String>()

    @Volatile
    var cancelled = false
        private set

    suspend fun await(): String =
        try {
            path.await()
        } catch (cancellation: CancellationException) {
            cancelled = true
            throw cancellation
        }

    fun release(answer: String) {
        path.complete(answer)
    }
}
