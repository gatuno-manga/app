package com.gatuno.features.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.isSelected
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.SensitiveContent
import com.gatuno.core.ffi.SettingsCard
import com.gatuno.core.ffi.SettingsEntry
import com.gatuno.core.ffi.SettingsHubState
import com.gatuno.core.ffi.SettingsWriteException
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.route.SettingsHubRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeScreenObject
import com.gatuno.testing.fakes.settingsHub
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private val TWO_FACTOR = R.string.settings_hub_two_factor
private val REQUESTS = R.string.settings_settings_book_requests
private val APPEARANCE = R.string.settings_hub_appearance
private val APP_LOCK = R.string.settings_hub_app_lock
private val DOWNLOADS = R.string.settings_settings_download_network
private val ABOUT = R.string.settings_about_title
private val READING = R.string.settings_settings_reading_section
private val SENSITIVE = R.string.settings_hub_sensitive
private val NOT_SAVED = R.string.settings_save_error
private val switch = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Switch)
private val GUEST = DesignR.string.common_guest

/** The settings list over the fake object, asserted on semantics (`SET-R1`, `SET-C9` to `SET-C12`, `SET-C18`). */
@RunWith(RobolectricTestRunner::class)
class SettingsHubPageTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private var fixture = HubFixture()

    private fun show(
        state: SettingsHubState = settingsHub(ana),
        change: HubFixture.() -> Unit = {},
    ) {
        fixture = HubFixture(state).apply(change)
        rule.setContent { fixture.Content() }
        rule.waitForIdle()
    }

    private fun become(state: SettingsHubState) {
        fixture.become(state)
        rule.waitForIdle()
    }

    private fun tap(row: SemanticsMatcher) {
        rule.onNode(row).performScrollTo().performClick()
        rule.waitForIdle()
    }

    /** What each row that opens a page says, in the order of the list; the back action has no text. */
    private fun rows(): List<List<String>> =
        rule.onAllNodes(hasClickAction() and switch.not()).fetchSemanticsNodes().mapNotNull { node ->
            node.config.getOrNull(SemanticsProperties.Text)?.map { it.text }
        }

    @Test
    fun `each entry of the state is a row, in its order`() {
        val turned = settingsHub(ana).let { it.copy(entries = it.entries.reversed()) }
        show(turned)

        val titles = rows().map { it.first() }
        val expected =
            listOf(
                R.string.settings_about_title,
                R.string.settings_hub_server,
                DOWNLOADS,
                APP_LOCK,
                R.string.settings_settings_reading_section,
                APPEARANCE,
                REQUESTS,
                TWO_FACTOR,
            )
        assertEquals(listOf(ana.displayName) + expected.map { stringRes(it) }, titles)
    }

    @Test
    fun `each tap opens the destination of its row, once`() {
        show()

        rows().drop(1).forEach { tap(row(it.first())) }
        assertEquals(SettingsEntry.entries.map { everyPage(it) }, fixture.opened)
    }

    @Test
    fun `a second tap while the page is coming opens nothing`() {
        show { pushes = true }
        val downloads = rule.onNode(row(DOWNLOADS)).performScrollTo()
        rule.mainClock.autoAdvance = false

        downloads.performClick()
        rule.mainClock.advanceTimeByFrame()
        downloads.performClick()
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()

        assertEquals(listOf<Destination>(Destination.DownloadRules), fixture.opened)
        rule.onNodeWithText("pushed").assertIsDisplayed()
    }

    @Test
    fun `only the entries with a page are drawn, and nothing else is in the list`() {
        show { opens = ::destinationOf }
        val built = listOf(APPEARANCE, READING, APP_LOCK, DOWNLOADS, ABOUT).map { stringRes(it) }
        val account = listOf(TWO_FACTOR, REQUESTS).map { stringRes(it) }
        assertEquals(listOf("Ana Reader") + account + built, rows().map { it.first() })

        become(settingsHub())
        assertEquals(listOf(stringRes(GUEST)) + built, rows().map { it.first() })

        tap(row(ABOUT))
        assertEquals(listOf<Destination>(Destination.About), fixture.opened)
    }

    @Test
    fun `each row with a page opens that page and no other`() {
        show { opens = ::destinationOf }

        rows().drop(1).forEach { tap(row(it.first())) }
        val pages =
            listOf(
                Destination.MfaSettings,
                Destination.RequestsList,
                Destination.Appearance,
                Destination.Reading,
                Destination.AppLock,
                Destination.DownloadRules,
                Destination.About,
            )
        assertEquals(pages, fixture.opened)
    }

    @Test
    fun `the rows that name what is chosen now follow the state`() {
        show()
        val theme = { name: Int -> stringRes(R.string.settings_hub_theme).replace("%1\$s", stringRes(name)) }
        rule.onNode(row(APPEARANCE)).assertTextEquals(
            stringRes(APPEARANCE),
            theme(R.string.settings_settings_theme_system),
        )
        rule.onNode(row(R.string.settings_hub_server) and hasText("gatuno.example")).assertExists()

        become(settingsHub(ana).copy(theme = AppTheme.TRUE_DARK, serverHost = "other.example:8443"))
        rule.onNode(row(theme(R.string.settings_settings_theme_true_dark))).assertExists()
        rule.onNode(row(R.string.settings_hub_server) and hasText("other.example:8443")).assertExists()
    }

    @Test
    fun `the app lock row comes and goes with the state`() {
        val without = settingsHub().let { it.copy(entries = it.entries - SettingsEntry.APP_LOCK) }
        show(without)
        rule.onNode(row(APP_LOCK)).assertDoesNotExist()

        become(settingsHub())
        tap(row(APP_LOCK))
        assertEquals(listOf<Destination>(Destination.AppLock), fixture.opened)

        become(without)
        rule.onNode(row(APP_LOCK)).assertDoesNotExist()
        rule.onNode(row(DOWNLOADS)).assertExists()
    }

    @Test
    fun `the card of a user shows the name, the email and the picture, and opens the profile`() {
        show()

        rule.onNode(row("Ana Reader")).assertTextEquals("Ana Reader", "ana@example.com")
        assertEquals(listOf(AVATAR), fixture.askedUrls())
        tap(row("Ana Reader"))
        assertEquals(listOf<Destination>(Destination.Profile), fixture.opened)
    }

    @Test
    fun `the card of a guest opens sign-in`() {
        show(settingsHub())

        rule.onNode(row(GUEST)).assertTextEquals(stringRes(GUEST), stringRes(R.string.settings_hub_guest_sign_in))
        tap(row(GUEST))
        assertEquals(listOf<Destination>(Destination.SignIn(null)), fixture.opened)
    }

    @Test
    fun `a user nothing is known of has a neutral card that opens the profile`() {
        show(settingsHub(SettingsCard.Unnamed))

        rule.onNode(row(DesignR.string.common_profile)).assertTextEquals(stringRes(DesignR.string.common_profile))
        tap(row(DesignR.string.common_profile))
        assertEquals(listOf<Destination>(Destination.Profile), fixture.opened)
    }

    @Test
    fun `a card with no email says the name alone`() {
        show(settingsHub(ana.copy(email = "")))
        rule.onNode(row("Ana Reader")).assertTextEquals("Ana Reader")
    }

    @Test
    fun `nothing of the user stays after the session ends or another begins`() {
        show()

        become(settingsHub())
        rule.onNodeWithText("Ana", substring = true).assertDoesNotExist()
        rule.onNodeWithText("ana@", substring = true).assertDoesNotExist()
        rule.onNode(row(TWO_FACTOR)).assertDoesNotExist()
        rule.onNode(row(REQUESTS)).assertDoesNotExist()

        become(settingsHub(SettingsCard.Known("Bruno", "bruno@example.com", null)))
        rule.onNode(row("Bruno")).assertTextEquals("Bruno", "bruno@example.com")
        rule.onNodeWithText("Ana", substring = true).assertDoesNotExist()
        assertEquals(listOf(AVATAR), fixture.askedUrls())
    }

    @Test
    fun `a screen reader stops at the title, the back action and each row, and at no caption`() {
        show()

        rule.onAllNodes(isHeading()).assertCountEquals(1)
        rule.onNode(isHeading()).assertTextEquals(stringRes(R.string.settings_hub_title))
        HubGroup.entries.forEach { rule.onNode(hasText(stringRes(it.caption))).assertDoesNotExist() }
        val described = SemanticsMatcher.keyIsDefined(SemanticsProperties.ContentDescription)
        rule.onAllNodes(described).assertCountEquals(1)
        rule.onAllNodes(button and hasText("", substring = true)).assertCountEquals(SettingsEntry.entries.size + 1)
        rule.onNode(hasContentDescription(stringRes(DesignR.string.page_back))).performClick()
        assertEquals(1, fixture.backs)
    }

    @Test
    @Config(qualifiers = "w1000dp-h800dp")
    fun `beside a page it draws no bar and the row of that page is selected`() {
        show { pane = PanePlacement.ListPane(Destination.DownloadRules) }

        rule.onNode(isHeading()).assertDoesNotExist()
        rule.onAllNodes(isSelected()).assertCountEquals(1)
        rule.onNode(tab and row(DOWNLOADS)).assertIsSelected()
        rule.onNode(tab and row("Ana Reader")).assertIsNotSelected()
        // It covers the two panes, so it selects nothing.
        rule.onNode(button and row(REQUESTS)).assertExists()

        rule.runOnIdle { fixture.pane = PanePlacement.ListPane(Destination.Profile) }
        rule.onNode(row("Ana Reader")).assertIsSelected()
        rule.onNode(row(DOWNLOADS)).assertIsNotSelected()

        become(settingsHub())
        rule.onAllNodes(isSelected()).assertCountEquals(0)
        rule.onNode(button and row(GUEST)).assertExists()
    }

    @Test
    fun `the place in the list survives a recreation, over a new object`() {
        fixture = HubFixture()
        val restoration = StateRestorationTester(rule)
        restoration.setContent { fixture.Content() }
        rule.onNode(row(ABOUT)).performScrollTo().assertIsDisplayed()

        restoration.emulateSavedInstanceStateRestore()

        rule.onNode(row(ABOUT)).assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "pt-w320dp-h480dp", fontScale = 2f)
    fun `with a large font on a small phone every row is reached`() {
        show()

        val rows = rule.onAllNodes(button and hasText("", substring = true))
        repeat(SettingsEntry.entries.size + 1) { index -> rows[index].performScrollTo().assertReachable() }
    }

    private fun SemanticsNodeInteraction.assertReachable() {
        assertIsDisplayed()
        assertTrue(getUnclippedBoundsInRoot().height >= 48.dp)
    }

    @Test
    fun `the sensitive content is one switch after the general rows, for a guest too`() {
        show(settingsHub())
        val all = rule.onAllNodes(hasClickAction() and hasText("", substring = true)).fetchSemanticsNodes()
        val titles = all.map { it.config[SemanticsProperties.Text].first().text }
        assertEquals(titles.indexOf(stringRes(READING)) + 1, titles.indexOf(stringRes(SENSITIVE)))
        val description = stringRes(R.string.settings_hub_sensitive_desc)
        rule.onNode(switch).assertTextEquals(stringRes(SENSITIVE), description).assertIsOff()
    }

    @Test
    fun `the sensitive switch asks for the other value and moves when it is stored`() {
        show()
        tap(switch)
        val asked = FakeScreenObject.Command("setSensitiveContent", listOf(SensitiveContent.SHOWN))
        assertEquals(
            listOf(asked),
            fixture.screens
                .single()
                .script.commands,
        )
        rule.onNode(switch).assertIsOff()

        become(settingsHub(ana).copy(sensitiveContent = SensitiveContent.SHOWN))
        rule.onNode(switch).assertIsOn()
        tap(switch)
        val last =
            fixture.screens
                .single()
                .script.commands
                .last()
        assertEquals(listOf(SensitiveContent.HIDDEN), last.arguments)
    }

    @Test
    fun `a failed write of the sensitive switch is said and the switch stays`() {
        show()
        fixture.screens
            .single()
            .script
            .answer("setSensitiveContent") { throw SettingsWriteException.Unreadable() }
        tap(switch)
        rule.onNodeWithText(stringRes(NOT_SAVED)).assertIsDisplayed()
        rule.onNode(switch).assertIsOff()
    }

    @Test
    fun `the ViewModel closes its object`() {
        val viewModel = SettingsHubViewModel(fixture.core, screenInputsOf(SettingsHubRoute))
        assertClosesItsHandles(viewModel, fixture.screens.single().script)
    }
}
