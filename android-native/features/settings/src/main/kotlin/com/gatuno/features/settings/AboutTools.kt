package com.gatuno.features.settings

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import com.gatuno.core.logs.ProviderLogFileIntents

/** Where the source of the app is, without the scheme, as the page shows it. */
internal const val SOURCE_ADDRESS = "github.com/gatuno-manga/app"

/** What the about page reaches outside itself: other apps, and the licences in the package. */
@Immutable
class AboutTools(
    val logs: LogHandOver,
    private val launcher: LogLauncher,
    val licences: LicenceSource,
) {
    /** Opens the source of the app in the browser, which makes the request; false when there is none. */
    fun openSource(): Boolean {
        val view = Intent(Intent.ACTION_VIEW, Uri.parse("https://$SOURCE_ADDRESS"))
        return launcher.open(view.addCategory(Intent.CATEGORY_BROWSABLE))
    }
}

@Composable
internal fun rememberAboutTools(): AboutTools {
    val context = LocalContext.current
    return remember(context) {
        val launcher = SystemLogLauncher(context)
        val logs = LogHandOver(ProviderLogFileIntents(context), launcher)
        AboutTools(logs, launcher, PackagedLicences(context.resources))
    }
}

/** The version of the build and its number, as the package manager has them. */
@Immutable
internal class AppVersion(
    val name: String,
    val number: Long,
)

internal fun appVersion(context: Context): AppVersion {
    val installed = context.packageManager.getPackageInfo(context.packageName, 0)
    return AppVersion(installed.versionName.orEmpty(), installed.longVersionCode)
}
