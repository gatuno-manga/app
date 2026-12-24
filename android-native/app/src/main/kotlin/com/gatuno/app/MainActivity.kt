package com.gatuno.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.remember
import com.gatuno.app.logs.ShareSheetLogExport
import com.gatuno.app.shell.AppThemeHost
import com.gatuno.app.shell.ShellCovers
import com.gatuno.app.shell.ShellDeps
import com.gatuno.app.shell.ShellHost
import com.gatuno.app.shell.ShellOptions
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.app.startup.Startup
import com.gatuno.app.startup.StartupHost
import com.gatuno.app.startup.StartupState
import com.gatuno.app.startup.SystemAppDataCleaner
import com.gatuno.app.startup.keepSplashWhile
import com.gatuno.featureapi.FeatureRegistry
import com.gatuno.featureapi.slot.FeatureSlot

/**
 * Follows the init contract (#564): the system splash stays until the `Core` accessor answers,
 * then the app is shown, or the init-error screen.
 *
 * The app is the shell of #398: the saved theme, the navigation host with its tabs and rail, and
 * the cover slot, which `app-lock` fills with its lock cover when it provides one.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val registry = FeatureRegistry.load()
        val covers = ShellCovers(locked = registry.slot(FeatureSlot.LockCover))
        val startup =
            Startup(ProcessCoreStart(applicationContext), ShareSheetLogExport(this), SystemAppDataCleaner(this))
        setContent {
            StartupHost(startup) { core ->
                AppThemeHost(core) {
                    val deps = remember(core) { ShellDeps(core, registry) }
                    ShellHost(deps, options = ShellOptions(covers))
                }
            }
        }
        keepSplashWhile { startup.state == StartupState.Starting }
    }
}
