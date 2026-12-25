package com.gatuno.features.authentication

import android.content.ClipData
import android.content.ClipDescription
import android.os.PersistableBundle
import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Immutable
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.Clipboard
import androidx.compose.ui.platform.LocalContext

private const val GROUP = 4

/**
 * The secret of a set-up, as the core handed it out. It is in no data class, no saved state and no
 * log: it lives in the memory of the ViewModel while the page shows it, and it does not print itself.
 */
@Immutable
class SetupSecret(
    val text: String,
) {
    /** In groups of four, for reading. */
    internal val grouped: String get() = text.chunked(GROUP).joinToString(" ")

    override fun toString(): String = "SetupSecret"
}

/** The backup codes, kept as a [SetupSecret] is. */
@Immutable
class BackupCodeList(
    internal val codes: List<String>,
) {
    /** One code per line: what is copied and shared. */
    val text: String get() = codes.joinToString("\n")

    override fun toString(): String = "BackupCodeList"
}

/** [text] for the clipboard, marked as sensitive: the system does not show it in its preview. */
internal fun secretClip(text: String): ClipEntry {
    val clip = ClipData.newPlainText("", text)
    clip.description.extras =
        PersistableBundle().apply { putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true) }
    return ClipEntry(clip)
}

/**
 * The clipboard for the text a user selects in a secret: what is copied is [secretClip], after
 * [clean] took out what is there only for reading.
 */
internal class SecretClipboard(
    private val clipboard: Clipboard,
    private val clean: (String) -> String = { it },
) : Clipboard by clipboard {
    override suspend fun setClipEntry(clipEntry: ClipEntry?) {
        val text = clipEntry?.clipData?.getItemAt(0)?.text
        clipboard.setClipEntry(text?.let { secretClip(clean(it.toString())) })
    }
}

/**
 * Keeps what the window shows out of screenshots, recordings and the thumbnail of the recent apps
 * while it is composed. The app lock sets the same flag for the whole app while it is on
 * (`LOCK-C8`), so a flag that was there before stays when this leaves.
 */
@Composable
internal fun SecureWindow() {
    val window = LocalContext.current.activity()?.window
    DisposableEffect(window) {
        val mine = window != null && window.attributes.flags and FLAG_SECURE == 0
        if (mine) window?.addFlags(FLAG_SECURE)
        onDispose { if (mine) window?.clearFlags(FLAG_SECURE) }
    }
}
