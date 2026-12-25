package com.gatuno.designsystem.components.atoms

import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.designsystem.components.organisms.AppLogoBar
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The profile action, in the logo bar of the home. */
@RunWith(RobolectricTestRunner::class)
class ProfileActionTest {
    @get:Rule
    val rule = createComposeRule()

    private var taps = 0

    private fun show(profile: ProfileSummary?) =
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) { AppLogoBar { ProfileAction(profile, onClick = { taps++ }) } }
        }

    private fun assertAction(name: String) {
        rule
            .onNodeWithContentDescription(name)
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button))
            .assertHeightIsEqualTo(48.dp)
            .performClick()
        assertEquals(1, taps)
    }

    @Test
    fun a_guest_is_asked_to_sign_in() {
        show(ProfileSummary.Guest)
        assertAction("Sign in")
    }

    @Test
    fun a_user_is_named() {
        show(ProfileSummary.SignedIn("Ana", null))
        assertAction("Profile: Ana")
    }

    @Test
    fun an_unknown_user_has_a_plain_action() {
        show(null)
        assertAction("Profile")
    }

    @Test
    fun the_logo_is_the_heading_of_the_bar() {
        show(null)
        rule.onNodeWithContentDescription("Gatuno").assert(isHeading())
    }
}
