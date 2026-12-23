package com.gatuno.designsystem.image

import coil3.decode.DataSource
import coil3.fetch.SourceFetchResult
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ImageException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import okio.FileSystem
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** The fetcher alone, over scripted paths and real files: the JVM needs no Rust library for it. */
@OptIn(ExperimentalCoroutinesApi::class)
class RustImageFetcherTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val bytes = byteArrayOf(1, 2, 3, 4, 5)

    private fun stored(name: String = "stored"): String = File(folder.root, name).apply { writeBytes(bytes) }.path

    private fun gone(name: String = "gone"): String = File(folder.root, name).path

    private fun fetcher(paths: ImagePaths) = RustImageFetcher(COVER, paths, FileSystem.SYSTEM)

    /** The failure of [block], which must fail. */
    private suspend fun failureOf(block: suspend () -> Unit): Throwable {
        try {
            block()
        } catch (failure: CancellationException) {
            throw failure
        } catch (expected: Exception) {
            return expected
        }
        fail("it did not fail")
        error("unreachable")
    }

    @Test
    fun it_asks_the_path_of_the_resource_once_and_hands_that_file_to_the_decoder() =
        runTest {
            val file = stored()
            val paths = ScriptedImagePaths({ file })

            val result = fetcher(paths).fetch() as SourceFetchResult

            assertEquals(listOf(COVER), paths.asked)
            assertEquals(DataSource.DISK, result.dataSource)
            result.source.use { assertArrayEquals(bytes, it.source().readByteArray()) }
        }

    @Test
    fun the_decoder_still_reads_a_file_that_is_removed_after_the_fetch() =
        runTest {
            val file = stored()

            val result = fetcher(ScriptedImagePaths({ file })).fetch() as SourceFetchResult
            assertTrue(File(file).delete())

            result.source.use { assertArrayEquals(bytes, it.source().readByteArray()) }
        }

    @Test
    fun a_file_that_is_gone_is_a_miss_and_is_asked_for_once_more() =
        runTest {
            val file = gone()
            // The second answer is the same path, written by then: the core downloaded it again.
            val paths = ScriptedImagePaths({ file }, { stored(File(file).name) })

            val result = fetcher(paths).fetch() as SourceFetchResult

            assertEquals(listOf(COVER, COVER), paths.asked)
            result.source.use { assertArrayEquals(bytes, it.source().readByteArray()) }
        }

    @Test
    fun a_file_that_is_gone_twice_fails_and_is_not_asked_for_a_third_time() =
        runTest {
            val paths = ScriptedImagePaths({ gone("first") }, { gone("second") }, { stored() })

            val failure = failureOf { fetcher(paths).fetch() }

            assertTrue(failure.toString(), failure is MissingImageFileException)
            assertEquals(2, paths.asked.size)
        }

    @Test
    fun a_typed_failure_is_thrown_as_it_is_and_never_asked_again() =
        runTest {
            val failures =
                listOf(
                    ImageException.TooLarge(),
                    ImageException.NotAnImage(),
                    ImageException.Unreachable(),
                    ImageException.Miss(),
                    ImageException.Refused(ErrorCode.Offline()),
                )
            for (typed in failures) {
                val paths = ScriptedImagePaths({ throw typed }, { stored() })

                val failure = failureOf { fetcher(paths).fetch() }

                assertSame(typed, failure)
                assertEquals(typed.toString(), 1, paths.asked.size)
            }
        }

    @Test
    fun a_typed_failure_of_the_refetch_is_thrown_as_it_is() =
        runTest {
            val typed = ImageException.Unreachable()
            val paths = ScriptedImagePaths({ gone() }, { throw typed }, { stored() })

            val failure = failureOf { fetcher(paths).fetch() }

            assertSame(typed, failure)
            assertEquals(2, paths.asked.size)
        }

    @Test
    fun cancelling_the_fetch_cancels_the_call_and_asks_nothing_more() =
        runTest {
            var cancelled = false
            val paths =
                ScriptedImagePaths(
                    {
                        try {
                            awaitCancellation()
                        } catch (cancellation: CancellationException) {
                            cancelled = true
                            throw cancellation
                        }
                    },
                    { stored() },
                )
            val fetch = launch { fetcher(paths).fetch() }
            runCurrent()
            assertEquals(1, paths.asked.size)
            assertFalse(cancelled)

            fetch.cancelAndJoin()

            assertTrue(cancelled)
            assertEquals(1, paths.asked.size)
        }
}
