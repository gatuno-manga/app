package com.gatuno.app.startup

import android.content.Context
import android.content.res.Configuration
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.printToString
import androidx.test.core.app.ApplicationProvider
import com.gatuno.app.ComposeHostRule
import com.gatuno.core.ffi.InitException
import com.gatuno.core.ffi.RecoveryError
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.Locale

/** One string per cause of the init error of #380, in both languages, and never the cause's name. */
@RunWith(RobolectricTestRunner::class)
class InitErrorMessagesTest {
    @get:Rule(order = 0)
    val host = ComposeHostRule()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    // One instance per cause: a recovery failure has one per reason. The helper's `when`s are
    // exhaustive, and `the_list_holds_every_cause` fails when a cause is added without a line here.
    private val causes: List<InitException> =
        RecoveryError.entries.map { InitException.RecoveryFailed(it) } +
            listOf(
                InitException.BootstrapUnreadable(),
                InitException.StorageUnavailable(),
                InitException.MigrationFailed(),
                InitException.SecretStoreUnavailable(),
                InitException.NetworkUnavailable(),
            )

    private fun messages(language: String): List<String> {
        val configuration = Configuration().apply { setLocale(Locale.forLanguageTag(language)) }
        val localized = ApplicationProvider.getApplicationContext<Context>().createConfigurationContext(configuration)
        return causes.map { localized.getString(it.messageRes()) }
    }

    /** The names a cause has in code, none of which a user may read. */
    private fun codeNames(cause: InitException): List<String> {
        val reason = (cause as? InitException.RecoveryFailed)?.reason?.name
        return listOfNotNull(cause::class.java.simpleName, reason, cause.message?.takeIf { it.isNotBlank() })
    }

    private fun theScreenShowsEachCauseAsItsMessageAndNeverItsName() {
        var cause by mutableStateOf(causes.first())
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                InitErrorScreen(StartupState.Failed(cause), null, InitErrorActions({}, {}, {}))
            }
        }
        for (next in causes) {
            cause = next
            rule.onNodeWithText(stringRes(next.messageRes())).assertIsDisplayed()
            val screen = rule.onRoot().printToString()
            codeNames(next).forEach { name -> assertFalse("$name is on the screen", screen.contains(name)) }
        }
    }

    @Test
    fun the_list_holds_every_cause() {
        val variants =
            InitException::class.java.declaredClasses.filter {
                InitException::class.java.isAssignableFrom(
                    it,
                )
            }
        // Every variant but the recovery failure, which counts once per reason.
        assertEquals(variants.size - 1 + RecoveryError.entries.size, causes.size)
        assertEquals(variants.toSet(), causes.map { it::class.java }.toSet())
        assertTrue(variants.any { it == InitException.NetworkUnavailable::class.java })
    }

    @Test
    fun every_cause_has_its_own_message_in_english_and_in_portuguese() {
        val english = messages("en")
        val portuguese = messages("pt")
        assertTrue((english + portuguese).all { it.isNotBlank() })
        assertEquals(causes.size, english.toSet().size)
        assertEquals(causes.size, portuguese.toSet().size)
        // No cause falls back to the other language.
        assertEquals(emptySet<String>(), english.toSet() intersect portuguese.toSet())
    }

    @Test
    @Config(qualifiers = "en")
    fun the_screen_shows_each_cause_in_english_and_never_its_name() =
        theScreenShowsEachCauseAsItsMessageAndNeverItsName()

    @Test
    @Config(qualifiers = "pt")
    fun the_screen_shows_each_cause_in_portuguese_and_never_its_name() =
        theScreenShowsEachCauseAsItsMessageAndNeverItsName()
}
