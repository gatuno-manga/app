package com.gatuno.features.reader

import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.ReaderPlace
import com.gatuno.core.ffi.ReaderScreen
import com.gatuno.core.ids.ImageSource
import com.gatuno.designsystem.image.ImagePaths
import com.gatuno.featureapi.screen.ScreenHandle
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.withContext
import java.io.File
import kotlin.coroutines.CoroutineContext

/**
 * What the text reader asks of the reader object: the files of its images and the places it
 * reports. It is kept by the ViewModel, so it lasts as long as the object.
 *
 * [departing] says that a neighbour was asked for, and nothing is reported then. The files are
 * read in [fetchContext], which a test sets to the one of the composition.
 */
internal class TextPages(
    private val screen: ScreenHandle<OpenReader, *>,
    private val departing: () -> Boolean,
    var fetchContext: CoroutineContext = Dispatchers.IO,
) : ImagePaths {
    /** The place the chapter was put at was reported already: a rebuilt screen does not again. */
    var placed = false

    /** The place the object last opened the chapter at; none before the text was laid out. */
    var openedAt: TextSpot? = null

    /** The whole text was on the screen and its end was told. */
    var wholeTold = false

    /**
     * The screen shows the text from [first] to [last] (`READ-C30`). [shown] is told the page the
     * object then is at.
     */
    fun visible(
        first: ReaderPlace,
        last: ReaderPlace,
        shown: ((Int) -> Unit)?,
    ) {
        if (departing()) return
        screen.command {
            it.screen.textVisible(first, last)
            shown?.invoke(it.screen.currentPage().toInt())
        }
    }

    /** The file of the image [resource] names, which is the reference of an image block. */
    override suspend fun path(resource: ImageResource): String {
        val reference = ImageSource((resource as ImageResource.Url).source)
        return withContext(Dispatchers.Main.immediate) {
            val path = ask { it.imageFile(reference) }
            if (File(path).exists()) {
                path
            } else {
                ask { it.reportImageMissing(reference) }
                ask { it.imageFile(reference) }
            }
        }
    }

    /** The file of [reference] was there and did not decode. */
    suspend fun undecodable(reference: ImageSource) = ask { it.reportImageUndecodable(reference) }

    /**
     * A command of the reader object that answers. Cancelling the caller cancels the call, which
     * stops a download nothing else waits for.
     */
    private suspend fun <T> ask(call: suspend (ReaderScreen) -> T): T {
        val answer = CompletableDeferred<T>()
        screen.command { open ->
            coroutineScope {
                val asked = async { runCatching { call(open.screen) } }
                answer.invokeOnCompletion { if (answer.isCancelled) asked.cancel() }
                asked.await().fold(answer::complete, answer::completeExceptionally)
            }
        }
        return try {
            answer.await()
        } finally {
            answer.cancel()
        }
    }
}
