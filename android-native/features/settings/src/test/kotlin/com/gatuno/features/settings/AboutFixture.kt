package com.gatuno.features.settings

import android.content.Intent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.performClick
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.DiagnosticsScreen
import com.gatuno.core.ffi.LogFileList
import com.gatuno.core.logs.LogFileIntent
import com.gatuno.core.logs.LogFileIntents
import com.gatuno.core.logs.LogFileUri
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.AboutRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeDiagnosticsScreen
import com.gatuno.testing.fakes.FakeSettings
import com.gatuno.testing.stringRes
import java.io.File
import kotlin.coroutines.EmptyCoroutineContext

internal val current = File("/logs/gatuno.log")
internal val rotated = File("/logs/gatuno.log.1")

/** The helper of `:core`, noting the files it is handed. It builds no URI: the provider is in `:app`. */
internal class FakeIntents : LogFileIntents {
    val shared = mutableListOf<List<File>>()
    val viewed = mutableListOf<File>()
    val share = Intent("share")
    val view = Intent("view")
    var refuses = false

    override fun uri(file: File): LogFileUri = error("the page builds no URI")

    override fun share(files: List<File>): LogFileIntent {
        shared += files
        return answer(share, files.first())
    }

    override fun view(file: File): LogFileIntent {
        viewed += file
        return answer(view, file)
    }

    private fun answer(
        intent: Intent,
        file: File,
    ) = if (refuses) LogFileIntent.Refused(file) else LogFileIntent.Built(intent)
}

/** Notes the intents it starts; with [hasApp] false no app is there for them. */
internal class FakeLauncher : LogLauncher {
    val shared = mutableListOf<Intent>()
    val opened = mutableListOf<Intent>()
    var hasApp = true

    override fun share(share: Intent): Boolean {
        shared += share
        return hasApp
    }

    override fun open(view: Intent): Boolean {
        opened += view
        return hasApp
    }
}

/** The `settings` object: a new diagnostics fake for each call. */
internal class DiagnosticsSettings : FakeSettings() {
    val screens = mutableListOf<FakeDiagnosticsScreen>()
    var answer: () -> LogFileList = { LogFileList(listOf(current.path, rotated.path)) }

    override fun openDiagnostics(): DiagnosticsScreen =
        FakeDiagnosticsScreen().also { screen ->
            screen.script.answer("logFiles") { answer() }
            screens += screen
        }
}

/** The about page over the fake core, in a back-stack entry of its own. */
internal class AboutFixture {
    val settings = DiagnosticsSettings()
    val core = FakeCore().also { it.settings = settings }
    val intents = FakeIntents()
    val launcher = FakeLauncher()
    var backs = 0
    var pane: PanePlacement by mutableStateOf(PanePlacement.Page)
    private val navigator =
        object : Navigator by Navigator.None {
            override fun back() {
                backs++
            }
        }

    @Composable
    private fun Content() {
        GatunoTheme(ThemeChoice.Light, false) {
            NavHost(rememberNavController(), startDestination = AboutRoute) {
                composable<AboutRoute> {
                    val context = ScreenContext(core, navigator = navigator, pane = pane)
                    AboutPage(context, LogHandOver(intents, launcher, EmptyCoroutineContext))
                }
            }
        }
    }

    fun show(rule: ComposeContentTestRule) {
        rule.setContent { Content() }
        rule.waitForIdle()
    }
}

internal fun ComposeContentTestRule.tap(label: Int) {
    onNode(hasText(stringRes(label)) and hasClickAction()).performClick()
    waitForIdle()
}
