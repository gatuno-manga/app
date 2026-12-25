package com.gatuno.features.settings

import android.app.Application
import android.content.Intent
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ApplicationProvider
import com.gatuno.testing.assertWhole
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The version, the link to the source and the note about the logs (`SET-C14`), in both languages. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AboutLinksTest {
    @get:Rule
    val rule = createComposeRule()

    private val page = AboutFixture()

    @Before
    fun installVersion() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val installed = shadowOf(app.packageManager).getInternalMutablePackageInfo(app.packageName)
        installed.versionName = "1.2.3"
        installed.longVersionCode = 45
    }

    @Test
    fun `the name and the version of the build are one stop`() {
        page.show(rule)

        rule.onNode(hasText("Gatuno") and hasText("Version 1.2.3 (45)")).assertIsDisplayed()
    }

    @Test
    fun `the source row hands the address to the browser and the app opens nothing else`() {
        page.show(rule)

        rule.tap(R.string.settings_source_title)

        val opened = page.launcher.opened.single()
        assertEquals(Intent.ACTION_VIEW, opened.action)
        assertEquals("https://github.com/gatuno-manga/app", opened.dataString)
        assertTrue(page.intents.viewed.isEmpty() && page.launcher.shared.isEmpty())
    }

    @Test
    fun `with no browser the page says so`() {
        page.launcher.hasApp = false
        page.show(rule)

        rule.tap(R.string.settings_source_title)

        val polite = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)
        rule
            .onNode(hasText(stringRes(R.string.settings_source_no_browser)) and (polite or hasAnyAncestor(polite)))
            .assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "pt")
    fun `in Portuguese the rows are buttons read as their title and description`() {
        page.show(rule)

        val button = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)
        rule.onNode(hasText("Licenças de código aberto") and hasText("Bibliotecas usadas pelo app")).assert(button)
        rule.onNode(hasText("Código-fonte") and hasText("github.com/gatuno-manga/app")).assert(button)
        rule.onNode(hasText("Gatuno") and hasText("Versão 1.2.3 (45)")).assertExists()
    }

    @Test
    fun `the note under the log rows says what the log holds and is no button`() {
        page.show(rule)

        val note = "The log holds the address of the server and the ids of books and chapters. It names no account."
        rule
            .onNodeWithText(note)
            .performScrollTo()
            .assertIsDisplayed()
            .assert(hasClickAction().not())
    }

    @Test
    @Config(qualifiers = "pt-w360dp-h640dp")
    fun `at twice the font size every text is whole`() {
        page.scale = 2f
        page.show(rule)

        val texts =
            listOf(
                R.string.settings_licences_title,
                R.string.settings_licences_desc,
                R.string.settings_source_title,
                R.string.settings_logs_contents,
            ).map(::stringRes)
        for (text in texts + "Versão 1.2.3 (45)") {
            rule.onNodeWithText(text, useUnmergedTree = true).performScrollTo()
            rule.assertWhole(text)
        }
        rule.tap(R.string.settings_licences_title)
        rule.assertWhole("Licenças")
    }
}
