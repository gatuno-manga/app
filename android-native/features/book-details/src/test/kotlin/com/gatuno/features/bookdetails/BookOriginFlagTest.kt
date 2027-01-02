package com.gatuno.features.bookdetails

import android.content.Context
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.gatuno.features.bookdetails.components.atoms.Flag
import com.gatuno.features.bookdetails.components.atoms.flagOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private val Marked = hasContentDescription("Original language", substring = true)

private class Named(
    val flag: Flag,
    val english: String,
    val portuguese: String,
)

private val Korean = Named(Flag.SouthKorea, "Korean", "coreano")
private val SimplifiedChinese = Named(Flag.China, "Chinese", "chinês")
private val TraditionalChinese = Named(Flag.Taiwan, "Chinese", "chinês")

private val Tags =
    mapOf(
        "ja" to Named(Flag.Japan, "Japanese", "japonês"),
        "ja-JP" to Named(Flag.Japan, "Japanese", "japonês"),
        "ko" to Korean,
        "ko-KR" to Korean,
        "zh" to SimplifiedChinese,
        "zh-CN" to SimplifiedChinese,
        "zh-Hans" to SimplifiedChinese,
        "zh-TW" to TraditionalChinese,
        "zh-Hant" to TraditionalChinese,
        "pt-BR" to Named(Flag.Brazil, "Portuguese", "português"),
        "en-US" to Named(Flag.English, "English", "inglês"),
        "en-GB" to Named(Flag.English, "English", "inglês"),
        "es-ES" to Named(Flag.Spain, "Spanish", "espanhol"),
        "es-419" to Named(Flag.Spain, "Spanish", "espanhol"),
        "fr-FR" to Named(Flag.France, "French", "francês"),
        "it-IT" to Named(Flag.Italy, "Italian", "italiano"),
        "de-DE" to Named(Flag.Germany, "German", "alemão"),
        "ru-RU" to Named(Flag.Russia, "Russian", "russo"),
        "id-ID" to Named(Flag.Indonesia, "Indonesian", "indonésio"),
        "th-TH" to Named(Flag.Thailand, "Thai", "tailandês"),
        "vi-VN" to Named(Flag.Vietnam, "Vietnamese", "vietnamita"),
    )

private val NoFlag = listOf("pt-PT", "zh-HK", "zh-SG", "ar", "xx", "not a tag", "")

private fun namesIn(name: Named.() -> String): Map<String, String> = Tags.mapValues { it.value.name() }

/** The flag of the original language over the cover of a book ("book-origin-flag"). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class BookOriginFlagTest {
    @get:Rule
    val rule = createComposeRule()

    private fun of(code: String?) = loaded(details().copy(book = Book.copy(originalLanguage = code)))

    private fun show(code: String?) = BookDetailsFixture(of(code)).also { it.show(rule) }

    /** Each tag the api or the website knows, and what it is called over the cover. */
    private fun assertNamed(
        prefix: String,
        names: Map<String, String>,
    ) {
        val fixture = show(null)
        names.forEach { (code, name) ->
            fixture.state = of(code)
            rule.onNodeWithContentDescription("$prefix: $name").assertExists()
        }
    }

    @Test
    fun `a language with a flag is named for a screen reader`() {
        assertNamed("Original language", namesIn { english })
    }

    @Test
    @Config(qualifiers = "pt-w390dp-h844dp")
    fun `the name of the language is in the language of the app`() {
        assertNamed("Idioma original", namesIn { portuguese })
    }

    @Test
    fun `no flag is drawn for a language that is not known or has none`() {
        val fixture = show(null)
        rule.onNode(Marked).assertDoesNotExist()

        NoFlag.forEach { code ->
            fixture.state = of(code)
            rule.onNode(Marked).assertDoesNotExist()
        }
    }

    @Test
    fun `each tag has its flag, the one of the chapter rows too`() {
        Tags.forEach { (code, named) -> assertEquals(code, named.flag, flagOf(code)) }
        NoFlag.forEach { assertNull(it, flagOf(it)) }
    }

    @Test
    fun `each flag has its own drawing at both sizes`() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val density = context.resources.displayMetrics.density

        fun size(id: Int): Pair<Int, Int> {
            val drawing = checkNotNull(context.getDrawable(id))
            return (drawing.intrinsicWidth / density).toInt() to (drawing.intrinsicHeight / density).toInt()
        }

        Flag.entries.forEach { flag ->
            assertEquals(flag.name, 16 to 16, size(flag.row))
            assertEquals(flag.name, 28 to 20, size(flag.cover))
        }
        assertEquals(
            Flag.entries.size * 2,
            Flag.entries
                .flatMap { listOf(it.row, it.cover) }
                .distinct()
                .size,
        )
    }

    @Test
    fun `the flag is small and at the foot of the cover, over nothing of the header`() {
        show("ja-JP")
        val flag = rule.onNode(Marked)
        flag.assertWidthIsEqualTo(28.dp).assertHeightIsEqualTo(20.dp)

        val bounds = flag.getBoundsInRoot()
        val title = rule.onNodeWithText("Red Blade").getBoundsInRoot()
        assertTrue("the flag is above the title", bounds.bottom < title.top)
        assertTrue("the flag is in the start half of the page", bounds.right < 390.dp / 2)
    }
}
