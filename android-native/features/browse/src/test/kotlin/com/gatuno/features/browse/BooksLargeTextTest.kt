package com.gatuno.features.browse

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.features.browse.components.atoms.OptionChip
import com.gatuno.features.browse.components.molecules.BooksControls
import com.gatuno.testing.assertWhole
import com.gatuno.testing.layoutOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SUBJECT = "subject"
private const val CHIP = "Mangá"

/** The controls of the books list with real text sizes, by the font scale (#880). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "pt")
class BooksLargeTextTest {
    @get:Rule
    val rule = createComposeRule()

    private var scale by mutableFloatStateOf(1f)
    private var width by mutableStateOf(390.dp)
    private var sort by mutableStateOf(BrowseListSort.ADDED_NEWEST)

    private fun start(content: @Composable () -> Unit) =
        rule.setContent {
            key(scale, width, sort) {
                CompositionLocalProvider(LocalDensity provides Density(1f, scale)) {
                    GatunoTheme(ThemeChoice.Light, false) { Box(Modifier.testTag(SUBJECT)) { content() } }
                }
            }
        }

    /** The control row as wide as in a window of [width], which has 16 dp on both sides. */
    private fun startControls() =
        start {
            val state = listed(3).let { it.copy(query = it.query.copy(sort = sort)) }
            BooksControls(state, rememberSheetOpeners(null), {}, Modifier.requiredWidth(width - 32.dp))
        }

    private fun show(
        scale: Float,
        width: Dp = 390.dp,
        sort: BrowseListSort = BrowseListSort.ADDED_NEWEST,
    ) {
        this.scale = scale
        this.width = width
        this.sort = sort
        rule.waitForIdle()
    }

    /** The height the chip is drawn with, read down a column between its corner and its text. */
    private fun chipHeight(): Int {
        val pixels = drawn()
        val background = pixels[10, 0]
        return (0 until pixels.height).count { pixels[10, it] != background }
    }

    /** `captureToImage` waits for a frame that Robolectric never draws. */
    private fun drawn(): PixelMap {
        val view = (rule.onRoot().fetchSemanticsNode().root as ViewRootForTest).view
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        rule.runOnUiThread { view.draw(Canvas(bitmap)) }
        return bitmap.asImageBitmap().toPixelMap()
    }

    @Test
    fun `a chip is 30 dp at font scale 1 and grows to keep its text off the border`() {
        start { OptionChip(CHIP, chosen = false, onChange = {}) }
        assertEquals(30, chipHeight())
        rule.onNodeWithTag(SUBJECT).assertHeightIsEqualTo(48.dp)

        for (next in listOf(1.3f, 1.5f, 2f)) {
            show(next)
            val text = rule.layoutOf(CHIP).size.height
            assertTrue("$text in ${chipHeight()} at $next", chipHeight() >= text + 8)
            rule.assertWhole(CHIP)
        }
    }

    @Test
    fun `every sort is whole at every font scale, down to a 320 dp window`() {
        val windows = listOf(320.dp, 360.dp, 390.dp).flatMap { window -> BrowseListSort.entries.map { window to it } }
        startControls()
        for (next in listOf(0.85f, 1f, 1.3f, 1.5f, 2f)) {
            for ((window, order) in windows) {
                show(next, window, order)
                rule.assertWhole(text(order.text))
            }
        }
    }

    @Test
    fun `the row keeps its height at font scale 1 and grows for a second line`() {
        startControls()
        val sort = text(BrowseListSort.ADDED_NEWEST.text)
        val label = rule.layoutOf(sort)
        assertEquals(1, label.lineCount)
        rule.onNodeWithTag(SUBJECT).assertHeightIsEqualTo(48.dp)
        show(1f, 320.dp)
        rule.onNodeWithTag(SUBJECT).assertHeightIsEqualTo(48.dp)

        show(2f)
        val large = rule.layoutOf(sort)
        assertEquals(2, large.lineCount)
        assertEquals("drawn smaller", label.layoutInput.style.fontSize, large.layoutInput.style.fontSize)
        assertTrue(rule.onNodeWithTag(SUBJECT).getUnclippedBoundsInRoot().height > 48.dp)
    }
}
