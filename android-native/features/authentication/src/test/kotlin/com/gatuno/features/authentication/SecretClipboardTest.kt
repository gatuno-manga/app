package com.gatuno.features.authentication

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.Clipboard
import androidx.compose.ui.platform.NativeClipboard
import androidx.test.core.app.ApplicationProvider
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** What the toolbar of a selection copies out of a secret. */
@RunWith(RobolectricTestRunner::class)
class SecretClipboardTest {
    private val system = SystemClipboard()

    private class SystemClipboard : Clipboard {
        var entry: ClipEntry? = null
        override val nativeClipboard: NativeClipboard =
            ApplicationProvider
                .getApplicationContext<Context>()
                .getSystemService(ClipboardManager::class.java)

        override suspend fun getClipEntry(): ClipEntry? = entry

        override suspend fun setClipEntry(clipEntry: ClipEntry?) {
            entry = clipEntry
        }
    }

    @Test
    fun `a selection is cleaned and marked as sensitive`() {
        val clipboard = SecretClipboard(system) { it.replace(" ", "") }
        runBlocking { clipboard.setClipEntry(ClipEntry(ClipData.newPlainText("plain text", "JBSW Y3DP"))) }

        val clip = checkNotNull(system.entry).clipData
        assertEquals("JBSWY3DP", clip.getItemAt(0).text)
        assertTrue(clip.description.extras.getBoolean(ClipDescription.EXTRA_IS_SENSITIVE))
    }
}
