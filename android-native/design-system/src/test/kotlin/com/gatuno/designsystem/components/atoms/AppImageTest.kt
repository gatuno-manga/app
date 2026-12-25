package com.gatuno.designsystem.components.atoms

import android.content.Context
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import coil3.ImageLoader
import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.R
import com.gatuno.designsystem.image.COVER
import com.gatuno.designsystem.image.ImagePaths
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.ProcessImageLoader
import com.gatuno.designsystem.image.ScriptedImagePaths
import com.gatuno.designsystem.image.WaitingAnswer
import com.gatuno.designsystem.image.currentImageLoader
import com.gatuno.designsystem.image.storedPicture
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode
import kotlin.coroutines.EmptyCoroutineContext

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
        style: ImageStyle = ImageStyle.Slot,
    ) = show(paths) { AppImage(COVER, style, contentDescription, Modifier.testTag(TAG), blurhash) }

    /** Draws [content] with its images answered by [paths], fetched and decoded as the rule runs. */
    private fun show(
        paths: ImagePaths,
        content: @Composable () -> Unit,
    ) = rule.setContent {
        GatunoTheme(ThemeChoice.Light, false) { ImagePathsProvider(paths, EmptyCoroutineContext, content) }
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

    private fun assertSize(
        width: Int,
        height: Int,
    ) = rule.onNodeWithTag(TAG).assertWidthIsEqualTo(width.dp).assertHeightIsEqualTo(height.dp)

    private fun assertErrorLabel(shown: ImageErrorLabel) {
        val label = rule.onNodeWithTag(ImageTestTags.ERROR_LABEL)
        if (shown == ImageErrorLabel.Shown) label.assertExists() else label.assertDoesNotExist()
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
        assertSize(160, 240)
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
        assertErrorLabel(ImageErrorLabel.Shown)
        rule.onNodeWithContentDescription(DESCRIPTION).assert(state(stringRes(R.string.common_image_unavailable)))
        assertEquals(1, paths.asked.size)
    }

    @Test
    fun an_image_that_failed_offline_shows_after_the_reconnection_and_says_nothing_meanwhile() {
        val second = CompletableDeferred<String>()
        val offline = ScriptedImagePaths({ throw ImageException.Unreachable() }, { second.await() })
        show(offline) { AppImage(COVER, ImageStyle.Slot, DESCRIPTION, blurhash = BLURHASH) }
        rule.waitForIdle()
        val unavailable = state(stringRes(R.string.common_image_unavailable))
        assertEquals(1, offline.asked.size)

        offline.reconnect()
        rule.waitForIdle()
        // It loads again under the tile, with the same state for a screen reader.
        assertEquals(2, offline.asked.size)
        assertPlaceholder(ImageTestTags.ERROR)
        rule.onNodeWithContentDescription(DESCRIPTION).assert(unavailable)

        second.complete(storedPicture(folder.root))
        rule.waitForIdle()
        assertPlaceholder(null)
        rule.onNodeWithContentDescription(DESCRIPTION).assert(state(null))
        assertEquals(emptyList<ImageResource>(), offline.waiting)
        offline.reconnect()
        rule.waitForIdle()
        assertEquals(2, offline.asked.size)
    }

    @Test
    fun each_reconnection_asks_once_for_an_image_that_keeps_failing() {
        val failure: suspend () -> String = { throw ImageException.Unreachable() }
        val flapping = ScriptedImagePaths(failure, failure, failure)
        show(flapping) { AppImage(COVER, ImageStyle.Slot, DESCRIPTION) }
        for (asked in 1..3) {
            rule.waitForIdle()
            assertEquals(asked, flapping.asked.size)
            assertEquals(listOf<ImageResource>(COVER), flapping.waiting)
            if (asked < 3) flapping.reconnect()
        }

        flapping.giveUp()
        rule.waitForIdle()
        assertEquals(3, flapping.asked.size)
        assertEquals(emptyList<ImageResource>(), flapping.waiting)
        assertPlaceholder(ImageTestTags.ERROR)
    }

    /** Only the native graphics refuse a file that is no picture. */
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun a_file_that_does_not_decode_does_not_wait_to_be_asked_again() {
        val text = folder.newFile("text").apply { writeText("not a picture") }
        val broken = ScriptedImagePaths({ text.path })
        show(broken) { AppImage(COVER, ImageStyle.Slot, DESCRIPTION) }
        rule.waitForIdle()
        assertPlaceholder(ImageTestTags.ERROR)
        assertEquals(emptyList<ImageResource>(), broken.waiting)
    }

    @Test
    fun only_the_images_on_screen_are_asked_again() {
        val list = LazyListState()
        val covers = List(20) { ImageResource.Url("/covers/$it.jpg") }
        val failure: suspend () -> String = { throw ImageException.Unreachable() }
        val offline = ScriptedImagePaths(*Array(60) { failure })
        show(offline) {
            LazyColumn(Modifier.height(480.dp), list) {
                items(covers) { AppImage(it, ImageStyle.Slot, contentDescription = null) }
            }
        }
        rule.runOnIdle { runBlocking { list.scrollToItem(10) } }
        rule.waitForIdle()
        val before = offline.asked.size
        val shown = offline.waiting.toSet()
        assertTrue(covers[10] in shown)
        assertFalse(covers[0] in shown)

        offline.reconnect()
        rule.waitForIdle()

        assertEquals(shown, offline.asked.drop(before).toSet())
        assertEquals(before + shown.size, offline.asked.size)
    }

    @Test
    fun a_file_that_is_gone_twice_shows_the_error_placeholder() {
        val gone = folder.root.resolve("gone").path
        val twice = ScriptedImagePaths({ gone }, { gone })
        show(twice) { AppImage(COVER, ImageStyle.Slot, DESCRIPTION) }
        rule.waitForIdle()
        assertPlaceholder(ImageTestTags.ERROR)
        assertEquals(2, twice.asked.size)
    }

    @Test
    fun a_file_that_is_gone_once_is_fetched_again_and_shows() {
        val once = ScriptedImagePaths({ folder.root.resolve("gone").path }, { storedPicture(folder.root) })
        show(once) { AppImage(COVER, ImageStyle.Slot, DESCRIPTION) }
        rule.waitForIdle()
        assertPlaceholder(null)
        rule.onNodeWithContentDescription(DESCRIPTION).assert(state(null))
        assertEquals(2, once.asked.size)
    }

    @Test
    fun leaving_the_composition_while_it_loads_cancels_the_call() {
        val waiting = WaitingAnswer()
        val asked = ScriptedImagePaths(waiting::await)
        var shown by mutableStateOf(true)
        show(asked) { if (shown) AppImage(COVER, ImageStyle.Slot, DESCRIPTION) }
        rule.waitForIdle()
        assertEquals(1, asked.asked.size)
        assertFalse(waiting.cancelled)

        try {
            shown = false
            rule.waitForIdle()

            assertTrue(waiting.cancelled)
            assertEquals(1, asked.asked.size)
        } finally {
            waiting.release(storedPicture(folder.root))
        }
    }

    @Test
    fun a_cover_is_200_by_300_and_its_error_tile_has_the_label() {
        show(DESCRIPTION, BLURHASH, ImageStyle.Cover)
        assertSize(200, 300)
        assertPlaceholder(ImageTestTags.BLURHASH)
        fail()
        assertSize(200, 300)
        assertPlaceholder(ImageTestTags.ERROR)
        assertErrorLabel(ImageErrorLabel.Shown)
        rule.onNodeWithContentDescription(DESCRIPTION).assert(state(stringRes(R.string.common_image_unavailable)))
    }

    @Test
    fun the_cover_of_a_row_is_70_by_100_and_its_error_tile_has_no_label() {
        show(DESCRIPTION, style = ImageStyle.RowCover)
        assertSize(70, 100)
        fail()
        assertSize(70, 100)
        assertPlaceholder(ImageTestTags.ERROR)
        assertErrorLabel(ImageErrorLabel.Hidden)
        // The slot still says it for a screen reader.
        rule.onNodeWithContentDescription(DESCRIPTION).assert(state(stringRes(R.string.common_image_unavailable)))
    }

    @Test
    fun the_error_tile_of_an_avatar_fits_every_size_and_has_no_label() {
        var size by mutableStateOf(AvatarSize.Small)
        val failing = ScriptedImagePaths({ throw ImageException.Miss() })
        show(failing) { AppImage(COVER, ImageStyle.avatar(size), DESCRIPTION, Modifier.testTag(TAG)) }
        for (next in AvatarSize.entries) {
            size = next
            rule.waitForIdle()
            val side = next.side
            rule.onNodeWithTag(TAG).assertWidthIsEqualTo(side).assertHeightIsEqualTo(side)
            rule.onNodeWithTag(ImageTestTags.ERROR).assertWidthIsEqualTo(side).assertHeightIsEqualTo(side)
            assertErrorLabel(ImageErrorLabel.Hidden)
        }
        assertEquals(1, failing.asked.size)
    }

    @Test
    fun a_loaded_avatar_is_a_described_image_of_its_size() {
        show(DESCRIPTION, style = ImageStyle.avatar(AvatarSize.Large))
        load()
        assertSize(56, 56)
        assertPlaceholder(null)
        rule
            .onNodeWithContentDescription(DESCRIPTION)
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Image))
            .assert(state(null))
    }

    @Test
    fun without_a_provider_an_image_draws_with_the_loader_of_the_process() {
        var loader: ImageLoader? = null
        rule.setContent { loader = currentImageLoader() }
        rule.waitForIdle()
        assertSame(ProcessImageLoader.of(context), loader)
    }

    @Test
    fun under_a_provider_an_image_draws_with_the_loader_of_the_provider() {
        var loader: ImageLoader? = null
        show(paths) { loader = currentImageLoader() }
        rule.waitForIdle()
        assertNotNull(loader)
        assertNotSame(ProcessImageLoader.of(context), loader)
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
