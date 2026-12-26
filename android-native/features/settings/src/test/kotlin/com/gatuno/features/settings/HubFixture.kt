package com.gatuno.features.settings

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.SettingsCard
import com.gatuno.core.ffi.SettingsEntry
import com.gatuno.core.ffi.SettingsHubScreen
import com.gatuno.core.ffi.SettingsHubState
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.imagePathsOf
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.FailureRoute
import com.gatuno.featureapi.route.SettingsHubRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeSettings
import com.gatuno.testing.fakes.FakeSettingsHubScreen
import com.gatuno.testing.fakes.ScriptedImages
import com.gatuno.testing.fakes.settingsHub
import com.gatuno.testing.stringRes
import kotlin.coroutines.EmptyCoroutineContext

internal const val AVATAR = "https://gatuno.example/avatar.png"
internal val ana = SettingsCard.Known("Ana Reader", "ana@example.com", AVATAR)

internal val button = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)
internal val tab = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Tab)

/** The row that says [text], whatever else it says. */
internal fun row(text: String): SemanticsMatcher = hasClickAction() and hasText(text)

internal fun row(text: Int): SemanticsMatcher = row(stringRes(text))

/** Every entry with a page, as it will be when each one is built. */
internal fun everyPage(entry: SettingsEntry): Destination =
    when (entry) {
        SettingsEntry.SECURITY -> Destination.MfaSettings
        SettingsEntry.BOOK_REQUESTS -> Destination.RequestsList
        SettingsEntry.APPEARANCE -> Destination.Appearance
        SettingsEntry.READING -> Destination.Reading
        SettingsEntry.APP_LOCK -> Destination.AppLock
        SettingsEntry.DOWNLOAD_RULES -> Destination.DownloadRules
        SettingsEntry.SERVER -> Destination.Welcome // its destination comes with #423
        SettingsEntry.ABOUT -> Destination.About
    }

@Composable
private fun PushedPage(modifier: Modifier = Modifier) {
    Text("pushed", modifier)
}

/** The settings list over the fake core, in a back-stack entry of its own. */
internal class HubFixture(
    private val first: SettingsHubState = settingsHub(ana),
) {
    /** The screen objects the page asked for, in order. */
    val screens = mutableListOf<FakeSettingsHubScreen>()
    val images = ScriptedImages()
    val core =
        FakeCore().also {
            it.images = images
            it.settings =
                object : FakeSettings() {
                    override fun openHub(): SettingsHubScreen = FakeSettingsHubScreen(first).also(screens::add)
                }
        }
    val opened = mutableListOf<Destination>()
    var backs = 0
    var pane: PanePlacement by mutableStateOf(PanePlacement.Page)
    var opens: (SettingsEntry) -> Destination? = ::everyPage

    /** The host pushes a page when one is opened, as the shell does. */
    var pushes = false
    private var controller: NavHostController? = null

    private val navigator =
        object : Navigator by Navigator.None {
            override fun open(destination: Destination) {
                opened += destination
                if (pushes) controller?.navigate(FailureRoute)
            }

            override fun back() {
                backs++
            }
        }

    /** The pictures the page asked for, in order. */
    fun askedUrls(): List<String> = images.asked.map { (it as ImageResource.Url).source }

    fun become(state: SettingsHubState) {
        screens.last().script.state = state
    }

    @Composable
    fun Content() {
        val pages = rememberNavController().also { controller = it }
        GatunoTheme(ThemeChoice.Light, false) {
            ImagePathsProvider(imagePathsOf(core), EmptyCoroutineContext) {
                NavHost(pages, startDestination = SettingsHubRoute) {
                    composable<SettingsHubRoute> {
                        SettingsHubPage(ScreenContext(core, navigator = navigator, pane = pane), opens)
                    }
                    composable<FailureRoute> { PushedPage() }
                }
            }
        }
    }
}
