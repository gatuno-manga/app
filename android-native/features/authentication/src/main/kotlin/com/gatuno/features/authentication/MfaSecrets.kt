package com.gatuno.features.authentication

import android.content.ClipData
import android.content.ClipDescription
import android.os.PersistableBundle
import androidx.compose.runtime.Immutable
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.Clipboard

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

/**
 * [text] for a screen reader: letter by letter, with a pause after each group. As it is written it
 * would be read as one word that cannot be typed.
 */
internal fun spelled(text: String): String = text.chunked(GROUP).joinToString(", ", transform = ::letters)

/**
 * A backup [code] for a screen reader, letter by letter too. The hyphen is part of the code, and the
 * server refuses a code without it, but a voice skips the sign: it is said as the word [hyphen].
 */
internal fun spelledCode(
    code: String,
    hyphen: String,
): String = code.split('-').joinToString(", $hyphen, ", transform = ::letters)

private fun letters(text: String): String = text.toList().joinToString(" ")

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
