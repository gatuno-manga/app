package com.gatuno.features.authentication

import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.res.Configuration
import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasContentDescriptionExactly
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onParent
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.lifecycle.Lifecycle
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.MfaCodeFieldError
import com.gatuno.core.ffi.MfaSettingsActivity
import com.gatuno.core.ffi.MfaSettingsFailure
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.core.ffi.MfaSettingsState
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.Relaunch
import com.gatuno.testing.fakes.mfaSettings
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import com.gatuno.designsystem.R as DesignR

private val TITLE = R.string.authentication_mfa_title
private val ENABLE = R.string.authentication_mfa_enable_button
private val RECONFIGURE = R.string.authentication_mfa_reconfigure_button
private val DISABLE = R.string.authentication_mfa_disable_button
private val CONFIRM = R.string.authentication_mfa_confirm_button
private val DONE = R.string.authentication_mfa_done_button
private val BACK = R.string.authentication_auth_back
private val RETRY = DesignR.string.error_retry
private val CANCEL = DesignR.string.common_cancel

private val enabled = MfaSettingsPhase.Enabled(7u)

private fun MfaSettingsState.failed(failure: SignInFailure) = copy(failure = MfaSettingsFailure.Other(failure))

/** The MFA page over the fake object of #411, asserted on semantics. */
@RunWith(RobolectricTestRunner::class)
class MfaSettingsScreenTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val fixture = AuthenticationFixture(Destination.MfaSettings)
    private val script get() = fixture.settings.script
    private val sent get() = script.commands.map { it.name }

    private fun show(state: MfaSettingsState) {
        fixture.show(rule)
        become(state)
    }

    private fun show(phase: MfaSettingsPhase) = show(mfaSettings(phase))

    private fun become(state: MfaSettingsState) {
        script.state = state
        rule.waitForIdle()
    }

    private fun systemBack() {
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
        rule.waitForIdle()
    }

    private fun assertLive(text: Int) = rule.onNode(hasText(stringRes(text)) and polite).assertExists()

    private fun assertGone(text: Int) = rule.onNodeWithText(stringRes(text)).assertDoesNotExist()

    private fun inDialog(label: Int) = rule.onNode(button(label) and hasAnyAncestor(isDialog()))

    private fun secured(): Boolean = rule.activity.window.attributes.flags and FLAG_SECURE != 0

    @Test
    fun `it loads with a named indicator and a way back`() {
        fixture.show(rule)

        rule.onNode(hasContentDescription(stringRes(DesignR.string.common_loading))).assertExists()
        rule.onNodeWithText(stringRes(TITLE)).assert(heading)
        rule.tap(BACK)
        assertEquals(1, fixture.navigator.backs)
    }

    @Test
    fun `a failed load is announced and can be tried again, and stays while it runs`() {
        val failed = mfaSettings(MfaSettingsPhase.Unavailable).failed(SignInFailure.NoAnswer)
        show(failed)
        assertLive(R.string.authentication_form_error_no_answer)

        script.answer("retry") { script.state = failed.copy(activity = MfaSettingsActivity.LOADING) }
        rule.tap(RETRY)

        assertEquals(listOf("retry"), sent)
        rule.onNode(button(RETRY)).assertIsNotEnabled()
        assertLive(R.string.authentication_form_error_no_answer)
    }

    @Test
    fun `only an untrusted certificate offers to restart the app`() {
        val unavailable = mfaSettings(MfaSettingsPhase.Unavailable)
        show(unavailable.failed(SignInFailure.NoAnswer))
        assertGone(DesignR.string.error_restart)

        become(unavailable.failed(SignInFailure.Failed(ErrorCode.Tls())))
        rule.tap(DesignR.string.error_restart)

        assertEquals(listOf(Relaunch.SAME_PLACE), fixture.relaunches)
    }

    @Test
    fun `offline has its own view, with the message of the server and a retry`() {
        show(mfaSettings(MfaSettingsPhase.Unavailable).failed(SignInFailure.Offline))

        assertLive(DesignR.string.offline_empty_title)
        assertLive(R.string.authentication_form_error_offline)
        rule.tap(RETRY)
        assertEquals(listOf("retry"), sent)
    }

    @Test
    fun `the status line is a heading, and off can be turned on without a question`() {
        show(MfaSettingsPhase.Disabled)
        rule.onNodeWithText(stringRes(R.string.authentication_mfa_status_disabled)).assert(heading).assert(polite)

        script.answer("beginSetup") {
            script.state = mfaSettings(MfaSettingsPhase.Disabled, MfaSettingsActivity.STARTING_SETUP)
        }
        rule.tap(ENABLE)
        rule.onNode(button(ENABLE)).assertIsNotEnabled().performClick()

        assertEquals(listOf("beginSetup"), sent)
    }

    @Test
    fun `on shows how many codes are left`() {
        show(MfaSettingsPhase.Enabled(7u))
        rule.onNodeWithText(stringRes(R.string.authentication_mfa_status_enabled)).assert(heading)
        rule.onNodeWithText("7 backup codes left").assertExists()

        become(mfaSettings(MfaSettingsPhase.Enabled(1u)))
        rule.onNodeWithText("1 backup code left").assertExists()
        become(mfaSettings(MfaSettingsPhase.Enabled(0u)))
        rule.onNodeWithText("No backup codes left").assertExists()
    }

    @Test
    fun `a reconfigure warns that the factor goes off before anything is sent`() {
        show(enabled)
        rule.tap(RECONFIGURE)

        val warning = stringRes(R.string.authentication_mfa_reconfigure_warning)
        rule.onNodeWithText(warning).assertExists()
        assertTrue("stays off until" in warning)
        assertTrue(sent.isEmpty())
        inDialog(CANCEL).performClick()
        rule.onNodeWithText(warning).assertDoesNotExist()
        assertTrue(sent.isEmpty())
    }

    @Test
    fun `a reconfigure asks for a code in a field with the focus and sends it`() {
        show(enabled)
        script.answer("reconfigure") { script.state = mfaSettings(enabled, MfaSettingsActivity.STARTING_SETUP) }
        rule.tap(RECONFIGURE)
        rule.onNode(field(CODE_LABEL)).assertIsFocused()
        rule.type(CODE_LABEL, "4F7A0-92CD1")
        inDialog(RECONFIGURE).performClick()
        rule.waitForIdle()

        assertEquals(listOf("reconfigure"), sent)
        assertEquals(listOf("4F7A0-92CD1"), script.commands.single().arguments)
        rule.onNode(field(CODE_LABEL)).assertDoesNotExist()
        rule.onNode(button(RECONFIGURE)).assertIsNotEnabled()
        rule.onNode(button(DISABLE)).assertIsNotEnabled()

        become(mfaSettings(MfaSettingsPhase.Setup))
        assertLive(R.string.authentication_mfa_setup_instructions)
        // The code of the question is not the one of the set-up.
        assertEquals("", rule.drawn(CODE_LABEL))
    }

    @Test
    fun `a wrong code to reconfigure is told on the page, and the next question starts empty`() {
        show(enabled)
        script.answer("reconfigure") {
            script.state = mfaSettings(enabled).copy(failure = MfaSettingsFailure.WrongCode)
        }
        rule.tap(RECONFIGURE)
        rule.type(CODE_LABEL, CODE)
        rule.onNode(field(CODE_LABEL)).performImeAction()
        rule.waitForIdle()

        assertEquals(listOf("reconfigure"), sent)
        assertLive(R.string.authentication_mfa_error_invalid_code)
        rule.onNodeWithText(stringRes(R.string.authentication_mfa_status_enabled)).assertExists()
        rule.tap(RECONFIGURE)
        assertEquals("", rule.drawn(CODE_LABEL))
    }

    @Test
    fun `a set-up that fails after the factor went off says that it is off and why`() {
        show(enabled)
        script.answer("reconfigure") {
            script.state = mfaSettings(MfaSettingsPhase.Disabled).failed(SignInFailure.Offline)
        }
        rule.tap(RECONFIGURE)
        rule.type(CODE_LABEL, CODE)
        inDialog(RECONFIGURE).performClick()
        rule.waitForIdle()

        assertLive(R.string.authentication_mfa_status_disabled)
        assertLive(R.string.authentication_form_error_offline)
        assertGone(R.string.authentication_mfa_status_enabled)
        rule.onNode(button(ENABLE)).assertIsEnabled()
    }

    @Test
    fun `a factor turned on elsewhere is told, with the state it has now`() {
        show(MfaSettingsPhase.Disabled)
        script.answer("beginSetup") {
            script.state = mfaSettings(enabled).copy(failure = MfaSettingsFailure.AlreadyOn)
        }
        rule.tap(ENABLE)

        assertLive(R.string.authentication_mfa_already_on)
        assertLive(R.string.authentication_mfa_status_enabled)
        rule.onNode(button(RECONFIGURE)).assertIsEnabled()
    }

    @Test
    fun `turning it off asks for a code in a field with the focus and sends it`() {
        show(enabled)
        script.answer("disable") { script.state = mfaSettings(enabled, MfaSettingsActivity.DISABLING) }
        rule.tap(DISABLE)
        rule.onNode(field(CODE_LABEL)).assertIsFocused()
        rule.type(CODE_LABEL, "4F7A0-92CD1")
        rule.onNode(field(CODE_LABEL)).performImeAction()
        rule.waitForIdle()

        assertEquals(listOf("4F7A0-92CD1"), script.commands.single().arguments)
        rule.onNode(field(CODE_LABEL)).assertDoesNotExist()
        rule.onNode(button(DISABLE)).assertIsNotEnabled()
        rule.onNode(button(RECONFIGURE)).assertIsNotEnabled()

        become(mfaSettings(enabled).copy(failure = MfaSettingsFailure.WrongCode))
        assertLive(R.string.authentication_mfa_error_invalid_code)
        // A new question starts with an empty field.
        rule.tap(DISABLE)
        assertEquals("", rule.drawn(CODE_LABEL))
    }

    @Test
    fun `a code that was not sent keeps the question open with the error`() = assertKeptOpen("disable", DISABLE)

    @Test
    fun `a code to reconfigure that was not sent keeps the question open with the error`() =
        assertKeptOpen("reconfigure", RECONFIGURE)

    private fun assertKeptOpen(
        command: String,
        action: Int,
    ) {
        show(enabled)
        script.answer(command) { script.state = mfaSettings(enabled).copy(codeError = MfaCodeFieldError.MISSING) }
        rule.tap(action)
        inDialog(action).performClick()
        rule.waitForIdle()

        val text = stringRes(R.string.authentication_mfa_code_required)
        rule.onNode(field(CODE_LABEL)).assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, text))
        inDialog(CANCEL).performClick()
        rule.tap(action)
        rule.onNode(field(CODE_LABEL)).assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.Error))
    }

    @Test
    fun `a refusal of the core is a live message`() {
        show(MfaSettingsPhase.Disabled)
        script.answer("beginSetup") { throw ErrorCode.ChangingServer() }
        rule.tap(ENABLE)

        assertLive(DesignR.string.error_code_changing_server)
        rule.onNode(button(ENABLE)).assertIsEnabled()
    }

    @Test
    fun `the set-up spells the secret for a screen reader and shows it in groups`() {
        show(MfaSettingsPhase.Setup)

        rule
            .onNodeWithText("JBSW Y3DP EHPK 3PXP")
            .assert(hasContentDescription("J B S W, Y 3 D P, E H P K, 3 P X P"))
        assertLive(R.string.authentication_mfa_setup_instructions)
        assertTrue(fixture.settings.secret !in script.state.toString())
    }

    @Test
    fun `the link goes to the authenticator app`() {
        show(MfaSettingsPhase.Setup)
        rule.tap(R.string.authentication_mfa_open_authenticator)

        assertEquals(listOf(fixture.settings.link), fixture.apps.opened)
        assertGone(R.string.authentication_mfa_no_authenticator_app)
    }

    @Test
    fun `with no authenticator app the page says to copy the secret`() {
        fixture.apps.hasAuthenticator = false
        show(MfaSettingsPhase.Setup)
        rule.tap(R.string.authentication_mfa_open_authenticator)

        val text = stringRes(R.string.authentication_mfa_no_authenticator_app)
        val notice = rule.onNodeWithText(text).assert(polite.or(hasAnyAncestor(polite))).getBoundsInRoot()
        val page = rule.onNodeWithText(stringRes(TITLE)).onParent().getBoundsInRoot()
        assertTrue("$notice in $page", notice.left > page.left && notice.right < page.right)
    }

    private fun clipboard() = rule.activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager

    private fun assertCopied(text: String) {
        val clip = checkNotNull(clipboard().primaryClip)
        assertEquals(text, clip.getItemAt(0).text)
        assertTrue(clip.description.extras.getBoolean(ClipDescription.EXTRA_IS_SENSITIVE))
        assertEquals("", clip.description.label)
    }

    @Test
    fun `the secret is copied without spaces and marked as sensitive`() {
        show(MfaSettingsPhase.Setup)
        rule.tap(R.string.authentication_mfa_copy_secret)

        assertCopied(fixture.settings.secret)
    }

    @Test
    fun `the first code is digits only and confirms the set-up`() {
        show(MfaSettingsPhase.Setup)
        rule.type(CODE_LABEL, "12a3 456")
        rule.tap(CONFIRM)

        assertEquals(listOf("123456"), script.commands.single().arguments)
    }

    @Test
    fun `a wrong first code is an error of the field, and the set-up stays`() {
        show(MfaSettingsPhase.Setup)
        rule.type(CODE_LABEL, CODE)
        script.answer("confirmSetup") {
            script.state = mfaSettings(MfaSettingsPhase.Setup).copy(failure = MfaSettingsFailure.WrongCode)
        }
        rule.tap(CONFIRM)

        val text = stringRes(R.string.authentication_mfa_error_invalid_code)
        rule
            .onNode(field(CODE_LABEL))
            .assertIsFocused()
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, text))
        rule.type(CODE_LABEL, "654321")
        assertEquals("654321", rule.drawn(CODE_LABEL))
    }

    @Test
    fun `no answer to the first code says that the factor may be on and asks for another`() {
        show(MfaSettingsPhase.Setup)
        become(mfaSettings(MfaSettingsPhase.Setup).failed(SignInFailure.NoAnswer))
        assertLive(R.string.authentication_mfa_setup_in_doubt)

        become(mfaSettings(MfaSettingsPhase.Setup).failed(SignInFailure.Offline))
        assertLive(R.string.authentication_form_error_offline)
    }

    @Test
    fun `back is held while the set-up is confirmed, and says why`() {
        show(mfaSettings(MfaSettingsPhase.Setup, MfaSettingsActivity.CONFIRMING_SETUP))
        rule.onNode(button(CANCEL)).assertIsNotEnabled()
        systemBack()
        rule.tap(BACK)

        assertEquals(0, fixture.navigator.backs)
        assertFalse(rule.activity.isFinishing)
        assertTrue(sent.isEmpty())
        rule.onNodeWithText(stringRes(R.string.authentication_mfa_confirming)).assertExists()

        become(mfaSettings(MfaSettingsPhase.BackupCodes))
        assertGone(R.string.authentication_mfa_confirming)
    }

    private fun stopped(): Boolean = rule.runOnUiThread { fixture.holds.stop() }.also { rule.waitForIdle() }

    private fun assertAnnounced(text: Int) =
        rule.onNode(hasText(stringRes(text)) and (polite or hasAnyAncestor(polite))).assertExists()

    @Test
    fun `every way out is held while the set-up is confirmed and until the codes are saved, and says why`() {
        show(MfaSettingsPhase.Setup)
        assertFalse(stopped())

        become(mfaSettings(MfaSettingsPhase.Setup, MfaSettingsActivity.CONFIRMING_SETUP))
        assertTrue(stopped())
        assertAnnounced(R.string.authentication_mfa_confirming)

        become(mfaSettings(MfaSettingsPhase.BackupCodes))
        assertTrue(stopped())
        assertAnnounced(R.string.authentication_mfa_save_codes_first)

        become(mfaSettings(enabled))
        assertFalse(stopped())
    }

    @Test
    fun `back from a set-up goes to the status, also after the app was left for the authenticator`() {
        show(MfaSettingsPhase.Setup)
        rule.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
        rule.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        systemBack()

        assertEquals(listOf("cancelSetup"), sent)
        assertFalse(rule.activity.isFinishing)
        rule.tap(BACK)
        assertEquals(listOf("cancelSetup", "cancelSetup"), sent)
        assertEquals(0, fixture.navigator.backs)
    }

    @Test
    fun `codes nobody saw are explained, and a new set-up is offered`() {
        show(mfaSettings(enabled).copy(failure = MfaSettingsFailure.CodesNotSeen))

        assertLive(R.string.authentication_mfa_codes_not_seen)
        rule.tap(RECONFIGURE)
        rule.type(CODE_LABEL, CODE)
        inDialog(RECONFIGURE).performClick()
        rule.waitForIdle()
        assertEquals(listOf("reconfigure"), sent)
    }

    @Test
    fun `the backup codes are shown under a live heading, copied and shared one per line`() {
        show(MfaSettingsPhase.BackupCodes)
        val codes = fixture.settings.codes

        rule.onNodeWithText(stringRes(R.string.authentication_mfa_backup_codes_title)).assert(heading).assert(polite)
        codes.forEach { rule.onNodeWithText(it).assertExists() }
        rule.tap(R.string.authentication_mfa_copy_codes)
        assertCopied(codes.joinToString("\n"))
        rule.tap(R.string.authentication_mfa_share_codes)
        assertEquals(listOf(codes.joinToString("\n")), fixture.apps.shared)
    }

    private fun assertSpelled(
        code: String,
        spelled: String,
    ) = rule.onNodeWithText(code).assert(hasContentDescriptionExactly(spelled))

    @Test
    fun `the backup codes are spelled for a screen reader, with the hyphen the server asks for`() {
        show(MfaSettingsPhase.BackupCodes)

        assertSpelled("4F7A0-92CD1", "4 F 7 A 0, hyphen, 9 2 C D 1")
        assertSpelled("09E1B-A85D7", "0 9 E 1 B, hyphen, A 8 5 D 7")
    }

    @Test
    @Config(qualifiers = "pt")
    fun `the backup codes are spelled in Portuguese`() {
        show(MfaSettingsPhase.BackupCodes)

        assertSpelled("4F7A0-92CD1", "4 F 7 A 0, hífen, 9 2 C D 1")
    }

    @Test
    fun `the codes are left only after the user says they are saved`() {
        show(MfaSettingsPhase.BackupCodes)
        rule.onNode(button(DONE)).assertIsNotEnabled()
        rule.onNode(button(BACK)).assertDoesNotExist()
        systemBack()
        rule.onNodeWithText(stringRes(R.string.authentication_mfa_save_codes_first)).assertExists()
        assertEquals(0, fixture.navigator.backs)
        assertFalse(rule.activity.isFinishing)

        val box = rule.onNode(isToggleable()).performScrollTo().assertIsOff()
        box.performClick().assertIsOn()
        rule.tap(DONE)
        assertEquals(listOf("codesSaved"), sent)

        // Codes that come later are not saved yet.
        become(mfaSettings(MfaSettingsPhase.Loading, MfaSettingsActivity.LOADING))
        fixture.settings.codes.forEach { rule.onNodeWithText(it).assertDoesNotExist() }
        become(mfaSettings(MfaSettingsPhase.BackupCodes))
        rule.onNode(isToggleable()).assertIsOff()
    }

    @Test
    fun `the window is secure while a secret shows and only then`() {
        show(enabled)
        assertFalse(secured())
        listOf(MfaSettingsPhase.Setup, MfaSettingsPhase.BackupCodes).forEach {
            become(mfaSettings(it))
            assertTrue(secured())
        }
        become(mfaSettings(MfaSettingsPhase.Loading, MfaSettingsActivity.LOADING))
        assertFalse(secured())
    }

    @Test
    fun `a window the app lock secured stays secure`() {
        rule.runOnUiThread { rule.activity.window.addFlags(FLAG_SECURE) }
        show(MfaSettingsPhase.Setup)
        become(mfaSettings(MfaSettingsPhase.Disabled))

        assertTrue(secured())
    }

    @Test
    @Config(qualifiers = "w1000dp-h800dp")
    fun `in the detail pane it has one heading of its own and no bar`() {
        fixture.pane = PanePlacement.DetailPane
        show(enabled)
        rule.onNodeWithText(stringRes(TITLE)).assert(heading)
        rule.onNode(button(BACK)).assertDoesNotExist()
        // The form column less its padding.
        rule.onNode(button(RECONFIGURE)).assertWidthIsEqualTo(432.dp)

        become(mfaSettings(MfaSettingsPhase.BackupCodes))
        rule.onAllNodes(heading).assertCountEquals(1)
        systemBack()
        rule.onNodeWithText(stringRes(R.string.authentication_mfa_save_codes_first)).assertExists()
    }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // the other mode has no width of a letter
    @Config(qualifiers = "pt-w320dp-h390dp", fontScale = 2f)
    fun `in a pane of a short window the heading is one line, so a large font leaves room for the content`() {
        fixture.pane = PanePlacement.DetailPane
        show(enabled)

        rule.onNodeWithText(stringRes(TITLE)).assert(heading)
        val title = rule.onNodeWithText(stringRes(TITLE)).getBoundsInRoot()
        assertTrue("$title", title.height < 100.dp)
        rule.onNode(button(DISABLE)).performScrollTo().assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "w1000dp-h800dp")
    fun `a change of the pane keeps the typed code and the box`() {
        show(MfaSettingsPhase.Setup)
        rule.type(CODE_LABEL, "123")
        fixture.pane = PanePlacement.DetailPane
        rule.waitForIdle()
        assertEquals("123", rule.drawn(CODE_LABEL))

        become(mfaSettings(MfaSettingsPhase.BackupCodes))
        rule.onNode(isToggleable()).performScrollTo().performClick()
        fixture.pane = PanePlacement.Page
        rule.waitForIdle()
        rule.onNode(isToggleable()).assertIsOn()
        assertEquals(1, fixture.authentication.settingsScreens.size)
    }

    @Test
    @Config(qualifiers = "pt-w320dp-h640dp", fontScale = 2f)
    fun `with a large font in Portuguese everything is reached and no code is cut`() {
        fixture.show(rule)
        fixture.settings.codes = List(8) { "4F7A0-92CD$it" }
        become(mfaSettings(MfaSettingsPhase.BackupCodes))
        fixture.settings.codes.forEach {
            val node =
                rule
                    .onNodeWithText(it)
                    .performScrollTo()
                    .assertIsDisplayed()
                    .fetchSemanticsNode()
            val layouts = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
            node.config
                .getOrNull(SemanticsActions.GetTextLayoutResult)
                ?.action
                ?.invoke(layouts)
            val layout = layouts.single()
            assertEquals(1, layout.lineCount)
            assertFalse(layout.hasVisualOverflow)
            assertTrue(layout.getLineRight(0) <= node.size.width)
        }
        rule.onNodeWithText("Eu guardei estes códigos").performScrollTo().assertIsDisplayed()
        rule.onNodeWithText("Concluir").performScrollTo().assertIsDisplayed()
        assertEquals(Configuration.ORIENTATION_PORTRAIT, rule.activity.resources.configuration.orientation)
    }
}
