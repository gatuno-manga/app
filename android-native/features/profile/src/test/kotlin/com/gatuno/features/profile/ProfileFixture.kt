package com.gatuno.features.profile

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.core.content.FileProvider
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ProfileIdentity
import com.gatuno.core.ffi.ProfileImageKind
import com.gatuno.core.ffi.ProfileState
import com.gatuno.core.ffi.ProfileUploadStart
import com.gatuno.core.ffi.ProfileUploadStatus
import com.gatuno.core.ffi.SignOutResult
import com.gatuno.core.ids.UploadId
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.imagePathsOf
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.ProfileRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeApp
import com.gatuno.testing.fakes.FakeProfileObject
import com.gatuno.testing.fakes.FakeProfileScreen
import com.gatuno.testing.fakes.FakeScreenObject
import com.gatuno.testing.fakes.ScriptedImages
import com.gatuno.testing.fakes.idleProfile
import com.gatuno.testing.stringRes
import java.io.File
import kotlin.coroutines.EmptyCoroutineContext
import androidx.compose.ui.graphics.Color as ComposeColor

internal const val AVATAR_URL = "https://gatuno.example/avatar.jpg"
internal const val BANNER_URL = "https://cdn.example/banner.jpg"

internal val reader =
    ProfileIdentity.Known("Ana Reader", "ana@example.com", avatarUrl = AVATAR_URL, bannerUrl = BANNER_URL)

internal val appContext: Context get() = ApplicationProvider.getApplicationContext()
internal val imageDirectory: File get() = File(appContext.cacheDir, "profile-images")

/** What is in the directory of the page now. */
internal fun imageFiles(): List<String> = imageDirectory.list().orEmpty().toList()

internal fun uriOf(file: File): Uri =
    FileProvider.getUriForFile(appContext, appContext.packageName + ".profile-images", file)

/**
 * `FileProvider` keeps the directories of an authority for the life of the process, and Robolectric
 * gives every test a new cache directory in one process.
 */
internal fun forgetProviderDirectories() {
    val field = FileProvider::class.java.getDeclaredField("sCache").apply { isAccessible = true }
    val cache = checkNotNull(field.get(null))
    synchronized(cache) { (cache as MutableMap<*, *>).clear() }
}

/** The width and height a JPEG file says in its header, or null when it is no JPEG. */
internal fun jpegSize(file: File): Pair<Int, Int>? {
    val bytes = file.readBytes().map { it.toInt() and BYTE }
    if (bytes.take(2) != listOf(BYTE, START_OF_IMAGE)) return null
    var at = 2
    while (bytes[at + 1] !in FRAMES) at += 2 + (bytes[at + 2] shl 8) + bytes[at + 3]

    fun number(offset: Int) = (bytes[at + offset] shl 8) + bytes[at + offset + 1]
    return number(WIDTH_AT) to number(HEIGHT_AT)
}

private const val BYTE = 0xFF
private const val START_OF_IMAGE = 0xD8
private val FRAMES = 0xC0..0xC2
private const val HEIGHT_AT = 5
private const val WIDTH_AT = 7

/**
 * Writes a picture of one colour in the directory of the page, as the camera app does. It is a PNG:
 * the JDK of the Nix shell links a libjpeg that takes the place of the one in Robolectric, and
 * reading a JPEG ends the test process. `ImageReductionInstrumentedTest` reads real photos.
 */
internal fun picture(
    name: String,
    width: Int = 8,
    height: Int = 8,
): File {
    imageDirectory.mkdirs()
    val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.BLUE) }
    val file = File(imageDirectory, name)
    file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
    return file
}

/** The two launches, noted; a test answers them through [results]. */
internal class FakeLauncher : ImageLauncher {
    lateinit var results: ImageResults
    val galleries = mutableListOf<Unit>()
    val cameras = mutableListOf<Uri>()
    var opens = true

    override fun openGallery(): Boolean {
        galleries += Unit
        return opens
    }

    override fun openCamera(target: Uri): Boolean {
        cameras += target
        return opens
    }
}

/** The `app` object: the sign-out command, noted. */
internal class SigningOut : FakeApp() {
    val script = FakeScreenObject(Unit)
    var gate: suspend () -> Unit = {}

    override suspend fun signOut(): SignOutResult {
        val answer: SignOutResult = script.command("signOut")
        gate()
        return answer
    }
}

/** What an upload was given: its kind and the file, whose [size] as a JPEG is read while it exists. */
internal data class Sent(
    val kind: ProfileImageKind,
    val file: File,
    val size: Pair<Int, Int>?,
)

/** The profile page over the fake core, in a back-stack entry of its own. */
internal class ProfileFixture(
    first: ProfileState = idleProfile(reader),
) {
    val profile = FakeProfileObject { first }
    val app = SigningOut().apply { script.answer("signOut") { SignOutResult.CLEARED } }
    val images = ScriptedImages()
    val launcher = FakeLauncher()
    val sent = mutableListOf<Sent>()
    val core =
        FakeCore().also {
            it.profile = profile
            it.app = app
            it.images = images
        }

    /** The accent of the theme the page is drawn in. */
    var primary = ComposeColor.Unspecified
        private set
    var backs = 0
    private val navigator =
        object : Navigator by Navigator.None {
            override fun back() {
                backs++
            }
        }
    var pane: PanePlacement by mutableStateOf(PanePlacement.Page)

    /** Null uses the launchers of the device. */
    var launchers: ImageLaunchers? =
        ImageLaunchers { results -> launcher.also { it.results = results } }

    /** A new one is what the end of the process leaves of the ViewModels. */
    var store = ViewModelStore()

    val screen: FakeProfileScreen get() = profile.screens.last()

    fun pageImages() = ProfileImages(appContext, EmptyCoroutineContext)

    /** Uploads run from now on, with ids from 1, until [end]. */
    fun acceptUploads() {
        screen.script.answer("upload") {
            val (kind, path) =
                screen.script.commands
                    .last()
                    .arguments
            val file = File(path as String)
            sent += Sent(kind as ProfileImageKind, file, jpegSize(file))
            set(kind, ProfileUploadStatus.UPLOADING)
            ProfileUploadStart.Started(UploadId(sent.size.toULong()))
        }
    }

    private fun set(
        kind: ProfileImageKind,
        status: ProfileUploadStatus,
    ) = change {
        if (kind == ProfileImageKind.AVATAR) {
            copy(avatarUpload = status, failure = null)
        } else {
            copy(bannerUpload = status, failure = null)
        }
    }

    fun change(state: ProfileState.() -> ProfileState) {
        screen.script.state = screen.script.state.state()
    }

    @Composable
    fun Content() {
        val owner =
            object : ViewModelStoreOwner {
                override val viewModelStore = store
            }
        CompositionLocalProvider(LocalViewModelStoreOwner provides owner) {
            GatunoTheme(ThemeChoice.Light, false) {
                val accent = MaterialTheme.colorScheme.primary
                SideEffect { primary = accent }
                ImagePathsProvider(imagePathsOf(core), EmptyCoroutineContext) {
                    NavHost(rememberNavController(), startDestination = ProfileRoute) {
                        composable<ProfileRoute> { Page() }
                    }
                }
            }
        }
    }

    @Composable
    private fun Page() {
        val context = ScreenContext(core, navigator = navigator, pane = pane)
        val fakes = launchers
        if (fakes == null) {
            checkNotNull(ProfileFeature().screen(Destination.Profile))(context)
        } else {
            ProfilePage(context, ProfileDevice(fakes, ::inline))
        }
    }

    private fun inline(context: Context) = ProfileImages(context, EmptyCoroutineContext)

    fun show(rule: ComposeContentTestRule) {
        rule.setContent { Content() }
        rule.waitForIdle()
    }
}

/** The button with this name, which is its text or its description. */
internal fun button(label: Int): SemanticsMatcher =
    SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button) and
        (hasText(stringRes(label)) or hasContentDescription(stringRes(label)))

internal fun ComposeContentTestRule.button(label: Int): SemanticsNodeInteraction =
    onNode(
        com.gatuno.features.profile
            .button(label),
    )
