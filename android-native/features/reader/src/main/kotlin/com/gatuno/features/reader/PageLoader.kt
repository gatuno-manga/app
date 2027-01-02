package com.gatuno.features.reader

import androidx.compose.runtime.mutableStateMapOf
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
 * its size. It decides nothing of how a page is downloaded, which is the reader object's.
 */
internal class PageLoader(
    private val scope: CoroutineScope,
    private val load: suspend (Int) -> PageSize,
) {
    private val known = mutableStateMapOf<Int, PageLoad>()
    private val running = mutableMapOf<Int, Job>()
    private var wanted = emptyList<Int>()

    fun of(page: Int): PageLoad? = known[page]

    /** The pages to have, the most wanted first. Any other that is being asked for is cancelled. */
    fun want(pages: List<Int>) {
        wanted = pages
        running.keys.filter { it !in pages }.forEach { running.remove(it)?.cancel() }
        known.keys.filter { known[it] == PageLoad.Failed && it !in pages }.forEach { known.remove(it) }
        next()
    }

    fun retry(page: Int) {
        known.remove(page)
        next()
    }

    /** The picture of [page] failed after its file was there. */
    fun failed(page: Int) {
        known[page] = PageLoad.Failed
    }

    private fun next() {
        while (running.size < AT_ONCE) {
            val page = wanted.firstOrNull { it !in running && it !in known } ?: return
            ask(page)
        }
    }

    private fun ask(page: Int) {
        lateinit var job: Job
        job =
            scope.launch(start = CoroutineStart.LAZY) {
                val answer = answerFor(page)
                // A page that was dropped and asked again belongs to the newer request.
                if (running[page] === job) {
                    running.remove(page)
                    known[page] = answer
                    next()
                }
            }
        running[page] = job
        job.start()
    }

    private suspend fun answerFor(page: Int): PageLoad =
        try {
            PageLoad.Loaded(load(page))
        } catch (_: ReaderPageException) {
            PageLoad.Failed
        } catch (_: ErrorCode) {
            PageLoad.Failed
        } catch (_: IOException) {
            PageLoad.Failed
        }
}
