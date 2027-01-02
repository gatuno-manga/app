package com.gatuno.app.shell

import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.test.core.app.ApplicationProvider
import com.gatuno.app.ComposeHostRule
import com.gatuno.app.R
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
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
import java.util.Locale

private data class Shown(
    val title: String,
    val width: Int,
    val scale: Float,
)

private fun casesOf(
    title: String,
    widths: List<Int> = listOf(360, 390),
): List<Shown> = widths.flatMap { width -> listOf(1f, 2f).map { Shown(title, width, it) } }

@Composable
private fun Bar(
    shown: Shown,
    actions: @Composable RowScope.() -> Unit = {},
) {
    CompositionLocalProvider(LocalDensity provides Density(1f, shown.scale)) {
        GatunoTheme(ThemeChoice.Light, false) {
            AppTopBar(shown.title, Modifier.requiredWidth(shown.width.dp), BackAction("<") {}, actions = actions)
        }
    }
}

/** Every page title of the app is whole in the top bar of a phone (#908). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
class PageTitlesTest {
    @get:Rule(order = 0)
    val host = ComposeHostRule()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    @Test
    fun every_title_in_english_and_portuguese_is_whole_beside_the_back_arrow() {
        val titles = titlesIn("en") + titlesIn("pt")
        // The search finds the titles of the features, in both languages.
        val known = listOf("Two-factor authentication", "Autenticação em dois fatores", "Downloads", "Livros")
        assertTrue("$titles", titles.containsAll(known))

        val cases = titles.flatMap(::casesOf)
        var shown by mutableStateOf(cases.first())
        rule.setContent { key(shown) { Bar(shown) } }
        val cut =
            cases.filter { case ->
                shown = case
                rule.waitForIdle()
                runCatching { rule.assertWhole(case.title) }.isFailure
            }
        assertTrue("cut: $cut", cut.isEmpty())
    }

    /** The list of book requests has the back arrow and "+" beside its title (#975). */
    @Test
    fun the_title_of_the_book_requests_is_whole_at_its_full_size_between_its_back_arrow_and_its_action() {
        val titles = listOf("en" to "Book requests", "pt" to "Pedidos de livros")
        titles.forEach { (language, title) -> assertTrue(title, title in titlesIn(language)) }

        val cases = titles.flatMap { (_, title) -> casesOf(title, listOf(320, 360, 390)) }
        var shown by mutableStateOf(cases.first())
        rule.setContent { key(shown) { Bar(shown) { AppIconButton(ShellIcons.Home, "+", {}) } } }
        cases.forEach { case ->
            shown = case
            rule.waitForIdle()
            rule.assertWhole(case.title)
            assertEquals(
                "$case",
                20.sp,
                rule
                    .layoutOf(case.title)
                    .layoutInput.style.fontSize,
            )
        }
    }
}

/**
 * The titles in the resources of the app and of all its features, by the name a title has: it ends in
 * `_title`, or starts with `app_shell_page_`. Titles of dialogs and cards are among them, which only
 * asks more of the bar; a question is always the title of one of those and is left out. So a
 * new page is covered without a change here.
 */
private fun titlesIn(language: String): Set<String> {
    val context = ApplicationProvider.getApplicationContext<Context>()
    val configuration = Configuration(context.resources.configuration)
    configuration.setLocale(Locale.forLanguageTag(language))
    val resources = context.createConfigurationContext(configuration).resources
    return stringsOf(resources)
        .filter { (name, text) -> isTitle(name) && !text.endsWith('?') }
        .map { (_, text) -> text }
        .toSet()
}

private fun isTitle(name: String): Boolean = name.endsWith("_title") || name.startsWith("app_shell_page_")

/** The strings by name: the ids of one type are numbered without a gap from the first one. */
private fun stringsOf(resources: Resources): Sequence<Pair<String, String>> {
    val first = R.string.app_shell_settings_title and FIRST_OF_TYPE
    return generateSequence(first) { it + 1 }
        .map { id -> runCatching { resources.getResourceEntryName(id) to resources.getString(id) }.getOrNull() }
        .takeWhile { it != null }
        .filterNotNull()
}

private const val FIRST_OF_TYPE = 0xFFFF0000.toInt()
