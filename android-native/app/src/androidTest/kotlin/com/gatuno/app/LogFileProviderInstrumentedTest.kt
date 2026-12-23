package com.gatuno.app

import android.content.Context
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.logs.LogFileUri
import com.gatuno.core.logs.ProviderLogFileIntents
import com.gatuno.core.logs.logDirectory
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/**
 * The provider's paths file reaches the log directory by stepping from `files` to `no_backup`.
 * Robolectric lays the two out as a device does; this shows it on a device.
 */
@RunWith(AndroidJUnit4::class)
class LogFileProviderInstrumentedTest {
    private val context: Context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun aLogFileIsServedThroughItsContentUriAndAFileBesideTheDirectoryGetsNone() {
        val directory = logDirectory(context)
        directory.mkdirs()
        val file = File(directory, "provider-test.log")
        val outside = File(directory.parentFile, "provider-test-outside.log")
        try {
            file.writeText("a log line")
            outside.writeText("not a log")

            val uri = (ProviderLogFileIntents(context).uri(file) as LogFileUri.Content).uri
            val served = context.contentResolver.openInputStream(uri)?.use { it.readBytes().decodeToString() }

            assertEquals("a log line", served)
            assertEquals(LogFileUri.Refused(outside), ProviderLogFileIntents(context).uri(outside))
        } finally {
            file.delete()
            outside.delete()
        }
    }
}
