package com.gatuno.features.reader

import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderPageException
import com.gatuno.designsystem.image.PageSize
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import java.io.IOException

/** What is known of a page that was asked for. */
internal sealed interface PageLoad {
    /** Its file was there, of this size. It is kept for as long as the chapter is open (`READ-C6`). */
    data class Loaded(
        val size: PageSize,
    ) : PageLoad

    /** It did not load; it is asked for again on Retry, or when it comes near again. */
    data object Failed : PageLoad
}

/** How many pages are asked for at once. The rest wait, and one that left the range is not asked. */
private const val AT_ONCE = 3

/**
 * Asks for the pages the screen wants (`READ-C34`): [load] fetches the file of a page and answers
 * its size, and [mayAskAgain] waits until a page that failed may be asked for again (#865). How a
 * page is downloaded, and when it is tried again, is the reader object's.
 */
internal class PageLoader(
    private val scope: CoroutineScope,
    private val load: suspend (Int) -> PageSize,
    private val mayAskAgain: suspend (Int) -> Boolean,
) {
    // One state a page, so that a page that arrives wakes only what draws it.
    private val known = HashMap<Int, MutableState<PageLoad?>>()
    private val running = mutableMapOf<Int, Job>()
    private val waiting = mutableMapOf<Int, Job>()
    private var wanted = emptyList<Int>()

    /** Counts the pages whose files arrived: a page told its size changes no column when it does. */
    var arrivals by mutableIntStateOf(0)
        private set

    private fun slot(page: Int): MutableState<PageLoad?> = known.getOrPut(page) { mutableStateOf(null) }

    fun of(page: Int): PageLoad? = slot(page).value

    private val failedPages: List<Int> get() = known.keys.filter { known[it]?.value == PageLoad.Failed }

    /** The pages to have, the most wanted first. Any other that is being asked for is cancelled. */
    fun want(pages: List<Int>) {
        wanted = pages
        running.keys.filter { it !in pages }.forEach { running.remove(it)?.cancel() }
        failedPages.filter { it !in pages }.forEach(::forget)
        next()
    }

    /** One Retry is for every page that failed: they most often failed for one reason. */
    fun retryFailed() {
        failedPages.forEach(::forget)
        next()
    }

    /** The picture of [page] failed after its file was there. */
    fun failed(
        page: Int,
        failure: Throwable,
    ) {
        slot(page).value = PageLoad.Failed
        // Only a file the reader object did not give is one it may give later.
        if (failure is ReaderPageException) await(page)
    }

    private fun forget(page: Int) {
        waiting.remove(page)?.cancel()
        slot(page).value = null
    }

    private fun await(page: Int) {
        waiting.remove(page)?.cancel()
        waiting[page] =
            scope.launch {
                val again = mayAskAgain(page)
                if (again && of(page) == PageLoad.Failed) {
                    waiting.remove(page)
                    slot(page).value = null
                    next()
                }
            }
    }

    private fun next() {
        while (running.size < AT_ONCE) {
            val page = wanted.firstOrNull { it !in running && of(it) == null } ?: return
            ask(page)
        }
    }

    private fun ask(page: Int) {
        lateinit var job: Job
        job =
            scope.launch(start = CoroutineStart.LAZY) {
                val answer = runCatching { load(page) }
                // A page that was dropped and asked again belongs to the newer request.
                if (running[page] === job) {
                    running.remove(page)
                    settle(page, answer)
                    next()
                }
            }
        running[page] = job
        job.start()
    }

    private fun settle(
        page: Int,
        answer: Result<PageSize>,
    ) {
        answer
            .onSuccess {
                slot(page).value = PageLoad.Loaded(it)
                arrivals++
            }.onFailure { failure ->
                val expected = failure is ReaderPageException || failure is ErrorCode || failure is IOException
                if (!expected) throw failure
                failed(page, failure)
            }
    }
}
