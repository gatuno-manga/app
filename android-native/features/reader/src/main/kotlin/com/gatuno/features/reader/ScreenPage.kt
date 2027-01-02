package com.gatuno.features.reader

import com.gatuno.core.ffi.ReaderScreen
import com.gatuno.designsystem.image.PageSource
import com.gatuno.featureapi.screen.ScreenHandle
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope

/** The page [page] of the open chapter, asked of the reader object. */
internal class ScreenPage(
    private val screen: ScreenHandle<OpenReader, *>,
    private val page: Int,
) : PageSource {
    override suspend fun file(): String = screen.ask { it.pageFile(page.toUInt()) }

    override suspend fun mayAskAgain(): Boolean = screen.ask { it.mayAskPageAgain(page.toUInt()) }

    override suspend fun missing() = screen.ask { it.reportPageMissing(page.toUInt()) }

    override suspend fun undecodable() = screen.ask { it.reportPageUndecodable(page.toUInt()) }
}

/**
 * A command of the reader object that answers. Cancelling the caller cancels the call, which stops
 * a download nothing else waits for. It only reads, and may wait for a server that is away, so it
 * holds no restart of the app back (#924).
 */
private suspend fun <T> ScreenHandle<OpenReader, *>.ask(call: suspend (ReaderScreen) -> T): T {
    val answer = CompletableDeferred<T>()
    unheld { open ->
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
