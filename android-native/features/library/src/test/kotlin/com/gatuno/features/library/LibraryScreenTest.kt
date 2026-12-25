package com.gatuno.features.library

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.isFocusable
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.core.ffi.ProfileSummaryListener
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.Subscription
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.imagePathsOf
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeAccount
import com.gatuno.testing.fakes.FakeSubscription
import com.gatuno.testing.fakes.ScriptedImages
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import kotlin.coroutines.EmptyCoroutineContext
import com.gatuno.designsystem.R as DesignR

private const val AVATAR = "https://example.com/avatars/1.png"
private const val NEW_AVATAR = "https://example.com/avatars/2.png"

/** An account the test drives like Rust: a subscriber is told [current] first, then each [tell]. */
private class WatchedAccount(
    private var current: ProfileSummary?,
) : FakeAccount() {
    private val listeners = mutableListOf<ProfileSummaryListener>()
    val subscription = FakeSubscription()
    var refusal: ErrorCode? = null

    override fun subscribeProfileSummary(listener: ProfileSummaryListener): Subscription {
        refusal?.let { throw it }
        listeners += listener
        current?.let(listener::value)
        return subscription
    }

    fun tell(next: ProfileSummary) {
        current = next
        listeners.forEach { it.value(next) }
    }
}

private class RecordingNavigator : Navigator {
    val opened = mutableListOf<Destination>()

    override fun open(destination: Destination) {
        opened += destination
    }

    override fun signedIn(returnTo: ReturnTarget?) = error("the library reports no sign-in")

    override fun back() = error("the library does not go back")
}

/**
 * The library tab over the fake core. Only the account and the images are scripted: a call of any
 * other object of the core has no handle and fails the test, so the screen loads nothing else.
 */
@RunWith(RobolectricTestRunner::class)
class LibraryScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private val navigator = RecordingNavigator()
    private val images = ScriptedImages()
    private var shown by mutableStateOf(true)

    private fun show(account: WatchedAccount) {
        val core =
            FakeCore().apply {
                this.account = account
                this.images = this@LibraryScreenTest.images
            }
        val screen = checkNotNull(LibraryFeature().screen(Destination.Library))
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                ImagePathsProvider(imagePathsOf(core), EmptyCoroutineContext) {
                    if (shown) screen(ScreenContext(core, navigator = navigator))
                }
            }
        }
        rule.waitForIdle()
    }

    /** What every user sees, with [action] as the name of the one thing to tap. */
    private fun assertPlaceholder(action: String) {
        rule.onNode(isHeading() and withText(R.string.library_library_title)).assertIsDisplayed()
        rule.onNode(isHeading() and withText(R.string.library_library_coming_soon_title)).assertIsDisplayed()
        rule.onNodeWithText(stringRes(R.string.library_library_coming_soon_body)).assertIsDisplayed()
        rule.onAllNodes(hasClickAction()).assertCountEquals(1)
        rule.onAllNodes(hasScrollToIndexAction()).assertCountEquals(0)
        rule
            .onNodeWithContentDescription(action)
            .assertIsDisplayed()
            .assertHasClickAction()
            .assertIsEnabled()
            .assert(isFocusable())
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button))
    }

    private fun withText(id: Int) =
        SemanticsMatcher("has the text of $id") { node ->
            node.config.getOrElse(SemanticsProperties.Text) { emptyList() }.any { it.text == stringRes(id) }
        }

    private fun named(name: String) = stringRes(DesignR.string.common_profile_named).replace("%1\$s", name)

    @Test
    fun `a guest sees the placeholder and a sign-in action`() {
        show(WatchedAccount(ProfileSummary.Guest))

        assertPlaceholder(stringRes(DesignR.string.common_sign_in))
        assertEquals(emptyList<ImageResource>(), images.asked)
    }

    @Test
    fun `a signed-in user sees the same placeholder with their name and avatar in the action`() {
        show(WatchedAccount(ProfileSummary.SignedIn("Ana", AVATAR)))

        assertPlaceholder(named("Ana"))
        assertEquals(listOf<ImageResource>(ImageResource.Url(AVATAR)), images.asked)
    }

    @Test
    fun `a user whose profile is not known yet has a plain profile action`() {
        show(WatchedAccount(ProfileSummary.SignedIn(null, null)))

        assertPlaceholder(stringRes(DesignR.string.common_profile))
        assertEquals(emptyList<ImageResource>(), images.asked)
    }

    @Test
    fun `the placeholder does not wait for the summary`() {
        show(WatchedAccount(null))

        assertPlaceholder(stringRes(DesignR.string.common_profile))
    }

    @Test
    fun `the screen survives a core that refuses the summary`() {
        show(WatchedAccount(ProfileSummary.Guest).apply { refusal = ErrorCode.ChangingServer() })

        assertPlaceholder(stringRes(DesignR.string.common_profile))
    }

    @Test
    fun `the action follows a sign-in, a new avatar and a sign-out`() {
        val account = WatchedAccount(ProfileSummary.Guest)
        show(account)

        account.tell(ProfileSummary.SignedIn("Ana", AVATAR))
        rule.waitForIdle()
        assertPlaceholder(named("Ana"))

        account.tell(ProfileSummary.SignedIn("Ana", NEW_AVATAR))
        rule.waitForIdle()
        assertEquals(listOf<ImageResource>(ImageResource.Url(AVATAR), ImageResource.Url(NEW_AVATAR)), images.asked)

        account.tell(ProfileSummary.Guest)
        rule.waitForIdle()
        assertPlaceholder(stringRes(DesignR.string.common_sign_in))
        rule.onNodeWithContentDescription(named("Ana")).assertDoesNotExist()
    }

    @Test
    fun `a tap opens the settings hub for a guest and for a signed-in user`() {
        val account = WatchedAccount(ProfileSummary.Guest)
        show(account)
        rule.onNodeWithContentDescription(stringRes(DesignR.string.common_sign_in)).performClick()
        assertEquals(listOf<Destination>(Destination.SettingsHub), navigator.opened)

        account.tell(ProfileSummary.SignedIn("Ana", null))
        rule.waitForIdle()
        rule.onNodeWithContentDescription(named("Ana")).performClick()
        assertEquals(listOf<Destination>(Destination.SettingsHub, Destination.SettingsHub), navigator.opened)
    }

    @Test
    fun `leaving the screen releases the subscription`() {
        val account = WatchedAccount(ProfileSummary.Guest)
        show(account)
        assertEquals(0, account.subscription.cancelCount)

        shown = false
        rule.waitForIdle()
        assertEquals(1, account.subscription.cancelCount)
    }

    @Test
    @Config(qualifiers = "pt")
    fun `the screen is in Portuguese on a Portuguese device`() {
        show(WatchedAccount(ProfileSummary.Guest))

        rule.onNodeWithText("Biblioteca").assertIsDisplayed()
        rule.onNodeWithText("Em breve").assertIsDisplayed()
        rule.onNodeWithContentDescription("Entrar").assertIsDisplayed()
    }

    @Test
    fun `the entry owns no other destination`() {
        assertNull(LibraryFeature().screen(Destination.Home))
        assertNull(LibraryFeature().screen(Destination.SettingsHub))
    }
}
