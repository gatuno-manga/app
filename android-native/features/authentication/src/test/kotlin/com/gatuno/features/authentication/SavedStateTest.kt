package com.gatuno.features.authentication

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.testing.fakes.mfaSettings
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** What an Activity writes to its saved state: the email, and no password, code or secret. */
@RunWith(RobolectricTestRunner::class)
class SavedStateTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private fun saved(): String {
        val out = Bundle()
        rule.activityRule.scenario.onActivity { activity ->
            ComponentActivity::class.java
                .getDeclaredMethod("onSaveInstanceState", Bundle::class.java)
                .apply { isAccessible = true }
                .invoke(activity, out)
        }
        return written(out)
    }

    /** Every value under [value], nested bundles and lists included, as text. */
    @Suppress("DEPRECATION") // the untyped `get` of a Bundle is what a walk over it needs
    private fun written(value: Any?): String =
        when (value) {
            is Bundle -> value.keySet().joinToString { "$it=${written(value.get(it))}" }
            is Iterable<*> -> value.joinToString { written(it) }
            is Array<*> -> value.joinToString { written(it) }
            is Map<*, *> -> value.entries.joinToString { "${written(it.key)}=${written(it.value)}" }
            else -> value.toString()
        }

    private fun show(destination: Destination) =
        AuthenticationFixture(destination).also {
            it.show(rule)
        }

    @Test
    fun `the challenge saves its return target and not the code, and no field for a token`() {
        show(Destination.MfaChallenge(ReturnTarget.Profile))
        rule.type(CODE_LABEL, "4F7A0-92CD1")

        val saved = saved()

        assertTrue(saved, "PROFILE" in saved)
        assertFalse("4F7A0-92CD1" in saved)
        assertFalse(saved, saved.contains("token", ignoreCase = true))
    }

    @Test
    fun `the MFA page saves no secret, link, backup code or typed code`() {
        val fixture = show(Destination.MfaSettings)
        val fake = fixture.settings
        fake.script.state = mfaSettings(MfaSettingsPhase.Setup)
        rule.type(CODE_LABEL, "271828")
        val setup = saved()
        assertTrue(listOf(fake.secret, "otpauth", "JBSW", "271828").none { it in setup })

        fake.script.state = mfaSettings(MfaSettingsPhase.BackupCodes)
        rule.waitForIdle()
        val codes = saved()
        assertTrue(fake.codes.none { it in codes })
    }

    @Test
    fun `sign-in saves the email and not the password`() {
        show(Destination.SignIn(null))
        rule.type(R.string.authentication_auth_email_label, EMAIL)
        rule.type(R.string.authentication_auth_password_label, SECRET)

        val saved = saved()

        assertTrue(saved, EMAIL in saved)
        assertFalse(SECRET in saved)
    }

    @Test
    fun `sign-up saves the email and neither password, shown or not`() {
        show(Destination.SignUp(null))
        rule.type(R.string.authentication_auth_email_label, EMAIL)
        rule.type(R.string.authentication_auth_password_label, SECRET)
        rule.type(R.string.authentication_auth_confirm_password_label, SECRET)

        val saved = saved()

        assertTrue(saved, EMAIL in saved)
        assertFalse(SECRET in saved)
    }
}
