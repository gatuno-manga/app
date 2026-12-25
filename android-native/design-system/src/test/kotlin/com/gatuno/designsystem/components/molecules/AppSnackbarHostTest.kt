package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpRect
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.assertWhole
import com.gatuno.testing.layoutOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

private const val MESSAGE = "Não foi possível carregar os livros."
private const val RETRY = "Tentar novamente"
private const val HOST = "host"

private data class Shown(
    val width: Dp,
    val scale: Float,
    val message: String = MESSAGE,
    val action: String? = RETRY,
    val stock: Boolean = false,
)

/** The snackbar with real text sizes: where its action sits, by the width and the font scale. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AppSnackbarHostTest {
    @get:Rule
    val rule = createComposeRule()

    private var shown by mutableStateOf(Shown(390.dp, 1f))

    @Composable
    private fun Subject(shown: Shown) {
        val state = remember { SnackbarHostState() }
        LaunchedEffect(Unit) { state.showSnackbar(shown.message, shown.action, duration = SnackbarDuration.Indefinite) }
        CompositionLocalProvider(LocalDensity provides Density(1f, shown.scale)) {
            GatunoTheme(ThemeChoice.Light, false) {
                Box(Modifier.requiredWidth(shown.width).testTag(HOST)) {
                    if (shown.stock) SnackbarHost(state) { Snackbar(it) } else AppSnackbarHost(state)
                }
            }
        }
    }

    private fun start() = rule.setContent { key(shown) { Subject(shown) } }

    private fun show(next: Shown) {
        shown = next
        rule.waitForIdle()
    }

    private fun message(): DpRect =
        rule.onNodeWithText(shown.message, useUnmergedTree = true).getUnclippedBoundsInRoot()

    private fun action(): DpRect = rule.onNode(hasText(RETRY) and hasClickAction()).getUnclippedBoundsInRoot()

    private fun height(): Dp = rule.onNodeWithTag(HOST).getUnclippedBoundsInRoot().height

    @Test
    fun at_font_scale_100_the_snackbar_is_laid_out_as_the_one_of_material() {
        start()
        for (width in listOf(320.dp, 390.dp, 834.dp)) {
            show(Shown(width, 1f, stock = true))
            val stock = Triple(message(), action(), height())
            show(Shown(width, 1f))
            assertEquals("$width", stock, Triple(message(), action(), height()))
        }
    }

    @Test
    fun at_font_scale_200_the_action_goes_under_the_message() {
        start()
        show(Shown(390.dp, 2f, stock = true))
        val before = height()
        show(Shown(390.dp, 2f))
        assertTrue("${message()} ${action()}", action().top >= message().bottom)
        assertTrue("${height()} of $before", height() < before * 0.75f)
    }

    @Test
    fun at_font_scale_200_an_action_that_fits_stays_beside_the_message() {
        start()
        show(Shown(390.dp, 2f, message = "Salvo"))
        assertTrue("${message()} ${action()}", action().left >= message().right)
        show(Shown(834.dp, 2f))
        assertTrue("${message()} ${action()}", action().left >= message().right)
    }

    @Test
    fun no_word_is_broken_at_any_width_and_font_scale() {
        start()
        val widths = 320..660 step 10
        val every = listOf(1f, 1.3f, 1.5f, 2f).flatMap { scale -> widths.map { Shown(it.dp, scale) } }
        for (next in every) {
            show(next)
            rule.assertWhole(MESSAGE)
            rule.assertWhole(RETRY)
            val beside = action().top < message().bottom
            if (beside) assertTrue("$next", rule.layoutOf(MESSAGE).lineCount <= 3)
        }
    }

    @Test
    fun a_message_without_an_action_is_laid_out_as_the_one_of_material_at_every_font_scale() {
        start()
        for (scale in listOf(1f, 2f)) {
            show(Shown(390.dp, scale, action = null, stock = true))
            val stock = message() to height()
            show(Shown(390.dp, scale, action = null))
            assertEquals(stock, message() to height())
        }
    }
}
