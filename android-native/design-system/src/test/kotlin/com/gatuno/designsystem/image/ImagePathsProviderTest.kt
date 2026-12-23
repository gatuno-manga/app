package com.gatuno.designsystem.image

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.atoms.AppImage
import com.gatuno.designsystem.components.atoms.ImageStyle
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.ScriptedImages
import com.gatuno.testing.fakes.pictureFile
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import kotlin.coroutines.EmptyCoroutineContext

private const val FIRST = "First cover"
private const val SECOND = "Second cover"

/**
 * The seam a screen test of a feature uses, with nothing but what a feature sees: `FakeCore` and
 * `ScriptedImages` of `:testing`, and the public provider and atom of this module.
 */
@RunWith(RobolectricTestRunner::class)
class ImagePathsProviderTest {
    @get:Rule
    val rule = createComposeRule()

    @get:Rule
    val folder = TemporaryFolder()

    private val images = ScriptedImages()
    private val core = FakeCore().also { it.images = images }
    private val other = ImageResource.Url("/avatars/7.png")

    private fun show() =
        rule.setContent {
            ImagePathsProvider(imagePathsOf(core), EmptyCoroutineContext) {
                AppImage(COVER, ImageStyle.Cover, FIRST)
                AppImage(other, ImageStyle.RowCover, SECOND)
            }
        }

    private fun assertState(
        description: String,
        state: Int?,
    ) {
        val matcher =
            if (state == null) {
                SemanticsMatcher.keyNotDefined(SemanticsProperties.StateDescription)
            } else {
                SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, stringRes(state))
            }
        rule.onNodeWithContentDescription(description).assert(matcher)
    }

    @Test
    fun a_test_shows_an_image_loading_then_loaded() {
        val path = CompletableDeferred<String>()
        images.answer(COVER) { path.await() }
        show()
        assertState(FIRST, R.string.common_loading)

        path.complete(pictureFile(folder.root).path)
        rule.waitForIdle()

        assertState(FIRST, null)
        assertEquals(1, images.asked.count { it == COVER })
    }

    @Test
    fun a_test_shows_an_image_that_failed() {
        images.answer(COVER) { throw ImageException.TooLarge() }
        show()
        rule.waitForIdle()

        assertState(FIRST, R.string.common_image_unavailable)
    }

    @Test
    fun an_image_with_no_answer_is_a_miss_and_each_image_gets_its_own_answer() {
        images.answer(COVER) { pictureFile(folder.root).path }
        show()
        rule.waitForIdle()

        assertState(FIRST, null)
        assertState(SECOND, R.string.common_image_unavailable)
        assertEquals(setOf(COVER, other), images.asked.toSet())
    }
}
