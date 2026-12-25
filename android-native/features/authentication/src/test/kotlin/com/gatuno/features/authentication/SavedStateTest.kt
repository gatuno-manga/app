package com.gatuno.features.authentication

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import com.gatuno.core.ffi.Destination
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** What an Activity writes to its saved state: the email, and no password. */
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

    private fun show(destination: Destination) {
        val fixture = AuthenticationFixture(destination)
        fixture.show(rule)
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
