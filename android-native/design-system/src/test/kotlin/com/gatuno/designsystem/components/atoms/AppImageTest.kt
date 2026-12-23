package com.gatuno.designsystem.components.atoms

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.ImageException
import com.gatuno.designsystem.R
import com.gatuno.designsystem.image.COVER
import com.gatuno.designsystem.image.ImagePaths
import com.gatuno.designsystem.image.ScriptedImagePaths
import com.gatuno.designsystem.image.storedPicture
import com.gatuno.designsystem.image.testImageLoader
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.awaitCancellation
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private const val TAG = "subject"
private const val DESCRIPTION = "Cover of Blue Period"
private const val BLURHASH = "LEHV6nWB2yk8pyo0adR*.7kCMdnj"

/** The three states of the image atom, over a loader whose paths the test answers. */
@RunWith(RobolectricTestRunner::class)
class AppImageTest {
    @get:Rule
    val rule = createComposeRule()

    @get:Rule
    val folder = TemporaryFolder()

    private val context: Context = ApplicationProvider.getApplicationContext()

    /** The answer of the one path request; the image loads until the test completes it. */
    private val answer = CompletableDeferred<String>()
    private val paths = ScriptedImagePaths({ answer.await() })

    private fun show(
        contentDescription: String?,
        blurhash: String? = null,
        paths: ImagePaths = this.paths,
    ) {
        val loader = testImageLoader(context, paths)
        val slot = ImageSlot(COVER, DpSize(160.dp, 240.dp), contentDescription, blurhash)
        rule.setContent { GatunoTheme(ThemeChoice.Light, false) { AppImage(slot, loader, Modifier.testTag(TAG)) } }
    }

    private fun load() {
        answer.complete(storedPicture(folder.root))
        rule.waitForIdle()
    }

    private fun fail() {
        answer.completeExceptionally(ImageException.Unreachable())
        rule.waitForIdle()
    }

    private fun state(text: String?) =
        if (text == null) {
            SemanticsMatcher.keyNotDefined(SemanticsProperties.StateDescription)
        } else {
            SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, text)
        }

    private fun assertPlaceholder(shown: String?) {
        for (tag in listOf(ImageTestTags.BLURHASH, ImageTestTags.PLAIN, ImageTestTags.ERROR)) {
            val node = rule.onNodeWithTag(tag)
            if (tag == shown) node.assertExists() else node.assertDoesNotExist()
        }
    }

    private fun assertLeftOutOfSemantics() {
        rule
            .onNodeWithTag(TAG)
            .assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.ContentDescription))
            .assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.Role))
            .assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.StateDescription))
        rule.onNodeWithText(stringRes(R.string.common_image_unavailable)).assertDoesNotExist()
        rule.onNodeWithContentDescription(stringRes(R.string.common_loading)).assertDoesNotExist()
    }

    @Test
    fun it_has_the_size_it_is_given() {
        show(DESCRIPTION)
        rule.onNodeWithTag(TAG).assertWidthIsEqualTo(160.dp).assertHeightIsEqualTo(240.dp)
    }

    @Test
    fun while_it_loads_it_is_a_described_image_that_says_it_is_loading() {
        show(DESCRIPTION)
        rule
            .onNodeWithContentDescription(DESCRIPTION)
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Image))
            .assert(state(stringRes(R.string.common_loading)))
        assertEquals(listOf(COVER), paths.asked.toList())
    }

    @Test
    fun while_it_loads_with_a_blurhash_the_blurhash_shows() {
        show(DESCRIPTION, BLURHASH)
        assertPlaceholder(ImageTestTags.BLURHASH)
    }

    @Test
    fun while_it_loads_without_a_blurhash_the_plain_placeholder_shows() {
        show(DESCRIPTION)
        assertPlaceholder(ImageTestTags.PLAIN)
    }

    @Test
    fun a_blurhash_that_cannot_be_decoded_shows_the_plain_placeholder() {
        show(DESCRIPTION, "not a blurhash")
        assertPlaceholder(ImageTestTags.PLAIN)
    }

    @Test
    fun once_loaded_the_placeholder_is_gone_and_only_the_description_is_said() {
        show(DESCRIPTION, BLURHASH)
        load()
        assertPlaceholder(null)
        rule
            .onNodeWithContentDescription(DESCRIPTION)
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Image))
            .assert(state(null))
    }

    @Test
    fun a_failure_shows_the_error_placeholder_says_so_and_is_not_asked_again() {
        show(DESCRIPTION, BLURHASH)
        fail()
        assertPlaceholder(ImageTestTags.ERROR)
        rule.onNodeWithContentDescription(DESCRIPTION).assert(state(stringRes(R.string.common_image_unavailable)))
        assertEquals(1, paths.asked.size)
    }

    @Test
    fun a_file_that_is_gone_twice_shows_the_error_placeholder() {
        val gone = folder.root.resolve("gone").path
        val twice = ScriptedImagePaths({ gone }, { gone })
        show(DESCRIPTION, paths = twice)
        rule.waitForIdle()
        assertPlaceholder(ImageTestTags.ERROR)
        assertEquals(2, twice.asked.size)
    }

    @Test
    fun a_file_that_is_gone_once_is_fetched_again_and_shows() {
        val once = ScriptedImagePaths({ folder.root.resolve("gone").path }, { storedPicture(folder.root) })
        show(DESCRIPTION, paths = once)
        rule.waitForIdle()
        assertPlaceholder(null)
        rule.onNodeWithContentDescription(DESCRIPTION).assert(state(null))
        assertEquals(2, once.asked.size)
    }

    @Test
    fun leaving_the_composition_while_it_loads_cancels_the_call() {
        var cancelled = false
        val waiting =
            ScriptedImagePaths({
                try {
                    awaitCancellation()
                } catch (cancellation: CancellationException) {
                    cancelled = true
                    throw cancellation
                }
            })
        val loader = testImageLoader(context, waiting)
        val slot = ImageSlot(COVER, DpSize(160.dp, 240.dp), DESCRIPTION)
        var shown by mutableStateOf(true)
        rule.setContent { if (shown) AppImage(slot, loader) }
        rule.waitForIdle()
        assertEquals(1, waiting.asked.size)
        assertFalse(cancelled)

        shown = false
        rule.waitForIdle()

        assertTrue(cancelled)
        assertEquals(1, waiting.asked.size)
    }

    @Test
    fun without_a_description_it_is_left_out_of_semantics_while_it_loads() {
        show(null, BLURHASH)
        assertPlaceholder(ImageTestTags.BLURHASH)
        assertLeftOutOfSemantics()
    }

    @Test
    fun without_a_description_it_is_left_out_of_semantics_once_loaded() {
        show(null)
        load()
        assertPlaceholder(null)
        assertLeftOutOfSemantics()
    }

    @Test
    fun without_a_description_it_is_left_out_of_semantics_when_it_failed() {
        show(null)
        fail()
        assertPlaceholder(ImageTestTags.ERROR)
        assertLeftOutOfSemantics()
    }
}
