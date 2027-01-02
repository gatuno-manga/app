package com.gatuno.features.profile

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.net.Uri
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.activity.result.ActivityResultRegistry
import androidx.activity.result.ActivityResultRegistryOwner
import androidx.activity.result.contract.ActivityResultContract
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTouchInput
import androidx.core.app.ActivityOptionsCompat
import androidx.lifecycle.ViewModelStore
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.ProfileIdentity
import com.gatuno.core.ffi.ProfileImageKind.AVATAR
import com.gatuno.core.ffi.ProfileImageKind.BANNER
import com.gatuno.core.ffi.ProfileUploadFailure
import com.gatuno.core.ffi.ProfileUploadReason
import com.gatuno.core.ffi.ProfileUploadStatus
import com.gatuno.core.ffi.SignOutResult
import com.gatuno.core.ids.UploadId
import com.gatuno.featureapi.PanePlacement
import com.gatuno.testing.fakes.idleProfile
import com.gatuno.testing.fakes.pictureFile
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowLooper
import com.gatuno.designsystem.R as DesignR

private val EDIT_AVATAR = R.string.profile_user_image_edit_avatar
private val EDIT_BANNER = R.string.profile_user_image_edit_banner
private val GALLERY = R.string.profile_user_image_source_gallery
private val CAMERA = R.string.profile_user_image_source_camera
private val SIGN_OUT = DesignR.string.common_logout
private val PHOTO = R.string.profile_user_me_title

private val live = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)
private val notLive = SemanticsMatcher.keyNotDefined(SemanticsProperties.LiveRegion)
private val heading = SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ProfilePageTest {
    @get:Rule
    val rule = createComposeRule()

    private var fixture = ProfileFixture()

    @Before
    fun forget() = forgetProviderDirectories()

    private fun show(identity: ProfileIdentity = reader) {
        fixture = ProfileFixture(idleProfile(identity))
        fixture.show(rule)
    }

    private fun tap(label: Int) {
        rule.button(label).performClick()
        rule.waitForIdle()
    }

    private fun choose(
        edit: Int,
        source: Int,
    ) {
        tap(edit)
        tap(source)
    }

    private fun answer(block: () -> Unit) {
        rule.runOnIdle(block)
        rule.waitForIdle()
    }

    private fun change(state: com.gatuno.core.ffi.ProfileState.() -> com.gatuno.core.ffi.ProfileState) =
        answer { fixture.change(state) }

    private fun busy(label: Int) =
        hasContentDescription(stringRes(label)) and live and
            SemanticsMatcher.expectValue(
                SemanticsProperties.StateDescription,
                stringRes(DesignR.string.common_loading),
            )

    @Test
    fun `it shows the name, the email, the two edit buttons and the sign-out button`() {
        show()

        rule.onNodeWithText("Ana Reader").assertExists()
        rule.onNodeWithText("ana@example.com").assertExists()
        rule.button(EDIT_AVATAR).assertIsEnabled().assert(notLive)
        rule.button(EDIT_BANNER).assertIsEnabled()
        rule.button(SIGN_OUT).assertIsEnabled()
    }

    @Test
    fun `while it loads there is one loading node, no edit button, and sign-out stays`() {
        show(ProfileIdentity.Loading)

        rule.onNode(hasContentDescription(stringRes(DesignR.string.common_loading)) and live).assertExists()
        rule.button(EDIT_AVATAR).assertDoesNotExist()
        rule.button(EDIT_BANNER).assertDoesNotExist()
        rule.button(SIGN_OUT).assertIsEnabled()
    }

    @Test
    fun `a user nothing is known of has a neutral name and can still change the images`() {
        show(ProfileIdentity.Unnamed)

        rule.onNodeWithText(stringRes(DesignR.string.common_profile)).assertExists()
        rule.button(EDIT_AVATAR).assertIsEnabled()
        assertEquals(emptyList<ImageResource>(), fixture.images.asked)
    }

    @Test
    fun `a guest has a name and no email, and cannot change the images`() {
        show(ProfileIdentity.Guest)

        rule.onNodeWithText(stringRes(DesignR.string.common_guest)).assertExists()
        rule.button(EDIT_AVATAR).assertIsNotEnabled().performClick()
        rule.button(EDIT_BANNER).assertIsNotEnabled().performClick()
        rule.onNodeWithText(stringRes(GALLERY)).assertDoesNotExist()
        rule.button(SIGN_OUT).assertIsEnabled()
    }

    @Test
    fun `both pictures go through the images of the core, are out of semantics, and may be missing`() {
        fixture = ProfileFixture()
        fixture.images.answer(ImageResource.Url(AVATAR_URL)) { throw ImageException.Unreachable() }
        fixture.show(rule)

        assertEquals(setOf(ImageResource.Url(AVATAR_URL), ImageResource.Url(BANNER_URL)), fixture.images.asked.toSet())
        rule
            .onAllNodes(hasContentDescription(stringRes(DesignR.string.common_image_unavailable)), true)
            .assertCountEquals(0)
        rule.onAllNodesWithText(stringRes(DesignR.string.common_image_unavailable)).assertCountEquals(0)
        rule.button(EDIT_AVATAR).assertIsEnabled()
        rule.button(EDIT_BANNER).assertIsEnabled()
    }

    @Test
    fun `both pictures that failed offline load after the reconnection with the page open`() {
        fixture = ProfileFixture()
        val pictures = setOf(ImageResource.Url(AVATAR_URL), ImageResource.Url(BANNER_URL))
        val reconnection = CompletableDeferred<Boolean>()
        pictures.forEach { picture -> fixture.images.answer(picture) { throw ImageException.Unreachable() } }
        fixture.images.askAgain = { reconnection.await() }
        fixture.show(rule)
        rule.waitForIdle()
        assertEquals(2, fixture.images.asked.size)

        val stored = pictureFile(appContext.cacheDir).path
        pictures.forEach { picture -> fixture.images.answer(picture) { stored } }
        reconnection.complete(true)
        rule.waitForIdle()

        assertEquals(
            pictures,
            fixture.images.asked
                .drop(2)
                .toSet(),
        )
        assertEquals(4, fixture.images.asked.size)
    }

    @Test
    fun `an image that uploads is a named busy live region with no button, and the other stays`() {
        show()
        change { copy(avatarUpload = ProfileUploadStatus.UPLOADING) }
        rule.onNode(busy(EDIT_AVATAR)).assertExists()
        rule.button(EDIT_AVATAR).assertDoesNotExist()
        rule.button(EDIT_BANNER).assertIsEnabled()

        change { copy(bannerUpload = ProfileUploadStatus.UPLOADING) }
        rule.onNode(busy(EDIT_AVATAR)).assertExists()
        rule.onNode(busy(EDIT_BANNER)).assertExists()
        rule.button(EDIT_BANNER).assertDoesNotExist()
    }

    /** The page as pixels. `captureToImage` waits for a frame that Robolectric never draws. */
    private fun drawn(): PixelMap {
        val view = (rule.onRoot().fetchSemanticsNode().root as ViewRootForTest).view
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        rule.runOnUiThread { view.draw(Canvas(bitmap)) }
        return bitmap.asImageBitmap().toPixelMap()
    }

    /** The overlay and the indicator are not in semantics of their own, so this reads the pixels. */
    @Test
    fun `an image that uploads is dimmed under a spinner`() {
        show()
        val before = drawn()
        rule.mainClock.autoAdvance = false
        fixture.change {
            copy(avatarUpload = ProfileUploadStatus.UPLOADING, bannerUpload = ProfileUploadStatus.UPLOADING)
        }
        rule.mainClock.advanceTimeBy(SPINNING)
        val during = drawn()

        for (label in listOf(EDIT_AVATAR, EDIT_BANNER)) {
            val image = rule.onNode(busy(label)).fetchSemanticsNode().boundsInRoot
            // Inside the image, beside the indicator and the icon that stands for a photo.
            val x = (image.left + image.width / 8).toInt()
            val y = image.center.y.toInt()
            assertTrue(during[x, y].luminance() < before[x, y].luminance())
            // The indicator is the one thing in the full primary colour: the overlay dims the rest.
            val middle = image.center.x.toInt()
            val across = middle - INDICATOR..middle + INDICATOR
            val down = image.top.toInt() + INDICATOR..y
            assertTrue(across.any { column -> down.any { row -> during[column, row] == fixture.primary } })
        }
    }

    @Test
    fun `the edit button of the banner has a tooltip with its name`() {
        show()
        rule.onNodeWithText(stringRes(EDIT_BANNER)).assertDoesNotExist()

        rule.button(EDIT_BANNER).performTouchInput { longClick() }

        rule.onNode(hasText(stringRes(EDIT_BANNER)) and heading.not()).assertExists()
        rule.onNodeWithText(stringRes(GALLERY)).assertDoesNotExist()
    }

    @Test
    fun `each failure has its message, as a live region, until it is gone`() {
        show()
        val messages =
            mapOf(
                ProfileUploadReason.UnsupportedType to stringRes(R.string.profile_user_image_error_type),
                ProfileUploadReason.TooLarge(5u) to "This image is too large. The limit is 5 MB.",
                ProfileUploadReason.Forbidden to stringRes(R.string.profile_user_image_error_forbidden),
                ProfileUploadReason.Network to stringRes(R.string.profile_user_image_error_network),
                ProfileUploadReason.Unknown to stringRes(R.string.profile_user_image_error_unknown),
            )
        for ((reason, text) in messages) {
            change { copy(failure = ProfileUploadFailure(AVATAR, reason)) }
            rule.onNode(hasText(text) and live).assertExists()
        }
        change { copy(failure = null) }
        rule.onNodeWithText(messages.values.last()).assertDoesNotExist()
        // The images of before are still there to change.
        rule.button(EDIT_AVATAR).assertIsEnabled()
    }

    @Test
    fun `a gallery image is uploaded as a JPEG no wider than the limit of its kind`() {
        show()
        fixture.acceptUploads()
        choose(EDIT_AVATAR, GALLERY)
        assertEquals(1, fixture.launcher.galleries.size)
        rule.onNodeWithText(stringRes(GALLERY)).assertDoesNotExist()
        val source = picture("wide.jpg", width = 1500)
        answer { fixture.launcher.results.picked(uriOf(source)) }
        val avatar = fixture.sent.single()
        assertEquals(AVATAR to (1024 to 5), avatar.kind to avatar.size)

        choose(EDIT_BANNER, GALLERY)
        answer { fixture.launcher.results.picked(uriOf(source)) }
        val banner = fixture.sent.last()
        assertEquals(BANNER to (1500 to 8), banner.kind to banner.size)
        rule.onNode(busy(EDIT_AVATAR)).assertExists()
        rule.onNode(busy(EDIT_BANNER)).assertExists()
    }

    @Test
    fun `a photo is written to the file the camera got, uploaded and deleted`() {
        show()
        fixture.acceptUploads()
        choose(EDIT_BANNER, CAMERA)
        val target = fixture.launcher.cameras.single()
        picture(checkNotNull(target.lastPathSegment), width = 3000)
        answer { fixture.launcher.results.captured(true) }

        val sent = fixture.sent.single()
        assertEquals(BANNER to (2048 to 5), sent.kind to sent.size)
        assertEquals(listOf(sent.file.name), imageFiles())
        change { copy(bannerUpload = ProfileUploadStatus.IDLE, bannerEnded = UploadId(1u)) }
        assertEquals(emptyList<String>(), imageFiles())
        rule.button(EDIT_BANNER).assertIsEnabled()
    }

    @Test
    fun `a cancelled pick and a cancelled photo call nothing and leave nothing`() {
        show()
        choose(EDIT_AVATAR, GALLERY)
        answer { fixture.launcher.results.picked(null) }
        choose(EDIT_AVATAR, CAMERA)
        // Some camera apps make the file before the person cancels.
        picture(
            checkNotNull(
                fixture.launcher.cameras
                    .single()
                    .lastPathSegment,
            ),
        )
        answer { fixture.launcher.results.captured(false) }

        assertTrue(
            fixture.screen.script.commands
                .isEmpty(),
        )
        assertEquals(emptyList<String>(), imageFiles())
        rule.button(EDIT_AVATAR).assertIsEnabled()
    }

    @Test
    fun `a device with no app to open says that something went wrong`() {
        show()
        fixture.launcher.opens = false
        choose(EDIT_AVATAR, CAMERA)

        rule.onNodeWithText(stringRes(R.string.profile_user_image_error_unknown)).assertExists()
        rule.button(EDIT_AVATAR).assertIsEnabled()
    }

    @Test
    fun `a second equal failure is a new message, so it is announced and scrolled to again`() {
        show()
        fixture.launcher.opens = false
        val message = hasText(stringRes(R.string.profile_user_image_error_unknown)) and live
        choose(EDIT_AVATAR, GALLERY)
        val first = rule.onNode(message).fetchSemanticsNode().id
        choose(EDIT_AVATAR, GALLERY)

        assertNotEquals(first, rule.onNode(message).fetchSemanticsNode().id)
    }

    @Test
    fun `the result of the camera is used after the process ended`() = afterProcessDeath(CAMERA)

    @Test
    fun `the result of the gallery is used after the process ended`() = afterProcessDeath(GALLERY)

    /** The shell takes the page away while the app is locked, and keeps its saved state and its ViewModel. */
    @Test
    fun `an image that arrives as the app locks is uploaded after the unlock`() {
        fixture = ProfileFixture(idleProfile(reader)).also { it.launchers = null }
        val registry = RecordingRegistry()
        var locked by mutableStateOf(false)
        rule.setContent {
            val kept = rememberSaveableStateHolder()
            if (!locked) kept.SaveableStateProvider("page") { Launching(registry) { fixture.Content() } }
        }
        fixture.acceptUploads()
        choose(EDIT_BANNER, GALLERY)
        val image = Intent().setData(uriOf(picture("picked.jpg", width = 100)))
        rule.runOnIdle {
            registry.dispatchResult(registry.codes.single(), Activity.RESULT_OK, image)
            locked = true
        }
        rule.waitForIdle()
        assertTrue(
            fixture.screen.script.commands
                .isEmpty(),
        )
        assertEquals(0, fixture.sent.size)

        rule.runOnIdle { locked = false }
        awaitUpload()
        assertEquals(BANNER, fixture.sent.single().kind)
    }

    private fun awaitUpload() =
        rule.waitUntil(WAIT) {
            // Robolectric makes the provider of the image on this thread, for the one that reads it.
            ShadowLooper.idleMainLooper()
            fixture.sent.isNotEmpty()
        }

    /** Over the launchers of the device: the page is built again from its saved state, with new ViewModels. */
    private fun afterProcessDeath(source: Int) {
        fixture.launchers = null
        val registry = RecordingRegistry()
        val tester = StateRestorationTester(rule)
        tester.setContent { Launching(registry) { fixture.Content() } }
        choose(EDIT_BANNER, source)
        rule.waitUntil(WAIT) { registry.codes.isNotEmpty() }
        val photo = registry.targets.single()?.lastPathSegment ?: "gallery.jpg"
        picture(photo, width = 100)
        picture("left.jpg")

        fixture.store = ViewModelStore()
        tester.emulateSavedInstanceStateRestore()
        rule.waitUntil(WAIT) { "left.jpg" !in imageFiles() }
        fixture.acceptUploads()
        val data = if (source == GALLERY) Intent().setData(uriOf(picture("picked.jpg", width = 100))) else null
        answer { registry.dispatchResult(registry.codes.single(), Activity.RESULT_OK, data) }

        awaitUpload()
        assertEquals(BANNER to (100 to 8), fixture.sent.single().let { it.kind to it.size })
    }

    @Test
    fun `sign-out calls its command once and shows no message for any result`() {
        show()
        val gate = CompletableDeferred<Unit>()
        fixture.app.gate = { gate.await() }
        fixture.app.script.answer("signOut") { SignOutResult.MAY_REMAIN }
        tap(SIGN_OUT)
        rule.button(SIGN_OUT).assertIsNotEnabled().performClick()
        answer { gate.complete(Unit) }

        assertEquals(1, fixture.app.script.commands.size)
        rule.button(SIGN_OUT).assertIsEnabled()
        rule.onNode(live).assertDoesNotExist()
        assertEquals(0, fixture.backs)

        fixture.app.script.answer("signOut") { throw ErrorCode.ChangingServer() }
        tap(SIGN_OUT)
        rule.onNode(live).assertDoesNotExist()
    }

    @Test
    fun `as a page it has its own bar, and in the detail pane only a heading`() {
        show()
        rule.onNodeWithText(stringRes(PHOTO)).assert(heading)
        tap(R.string.profile_user_me_back)
        assertEquals(1, fixture.backs)

        answer { fixture.pane = PanePlacement.DetailPane }
        rule.onNodeWithText(stringRes(PHOTO)).assert(heading)
        rule.button(R.string.profile_user_me_back).assertDoesNotExist()
    }

    @Test
    @Config(qualifiers = "w640dp-h320dp-land", fontScale = 2f)
    fun `in a short window with a large font everything can be scrolled to`() {
        show()
        change { copy(failure = ProfileUploadFailure(AVATAR, ProfileUploadReason.Network)) }

        rule.button(SIGN_OUT).performScrollTo().performClick()
        rule.button(EDIT_AVATAR).performScrollTo().performClick()
        rule.button(CAMERA).performScrollTo().performClick()
        rule.waitForIdle()

        assertEquals(1, fixture.launcher.cameras.size)
        assertFalse(
            fixture.app.script.commands
                .isEmpty(),
        )
    }

    @Test
    fun `the sheet is named after the image it changes`() {
        show()
        tap(EDIT_BANNER)

        rule.onNode(hasText(stringRes(EDIT_BANNER)) and heading).assertExists()
        rule.onNodeWithContentDescription(stringRes(EDIT_AVATAR)).assertExists()
    }
}

private const val WAIT = 10_000L

/** Long enough for the indicator to have drawn a part of its circle. */
private const val SPINNING = 700L

/** Half the width of the larger indicator, in pixels of the 1x test screen. */
private const val INDICATOR = 20

@Composable
private fun Launching(
    registry: ActivityResultRegistry,
    content: @Composable () -> Unit,
) {
    val owner =
        object : ActivityResultRegistryOwner {
            override val activityResultRegistry = registry
        }
    CompositionLocalProvider(LocalActivityResultRegistryOwner provides owner, content = content)
}

/** Notes what is launched and answers nothing by itself. */
private class RecordingRegistry : ActivityResultRegistry() {
    val codes = mutableListOf<Int>()
    val targets = mutableListOf<Uri?>()

    override fun <I, O> onLaunch(
        requestCode: Int,
        contract: ActivityResultContract<I, O>,
        input: I,
        options: ActivityOptionsCompat?,
    ) {
        codes += requestCode
        targets += input as? Uri
    }
}
