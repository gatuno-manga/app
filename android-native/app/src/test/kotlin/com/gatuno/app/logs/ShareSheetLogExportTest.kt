package com.gatuno.app.logs

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.ApplicationInfo
import android.content.pm.ResolveInfo
import android.net.Uri
import com.gatuno.app.forgetFileProviderDirectories
import com.gatuno.core.logs.LogFileIntent
import com.gatuno.core.logs.LogFileIntents
import com.gatuno.core.logs.LogFileUri
import com.gatuno.core.logs.ProviderLogFileIntents
import com.gatuno.core.logs.logDirectory
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.io.File
import java.util.concurrent.Executors

/**
 * The export of the init-error screen. No test here builds a `Core` or an accessor: the export
 * reads the log directory and works when `Core` was never built.
 */
@RunWith(RobolectricTestRunner::class)
class ShareSheetLogExportTest {
    private val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
    private val intents = ProviderLogFileIntents(activity)

    @Before
    fun setUp() = forgetFileProviderDirectories()

    private fun logFile(
        name: String,
        modified: Long,
    ): File {
        val directory = logDirectory(activity)
        directory.mkdirs()
        return File(directory, name).apply {
            writeText(name)
            setLastModified(modified)
        }
    }

    private fun installReceiverOf(action: String) {
        val mail = ActivityInfo()
        mail.packageName = "com.example.mail"
        mail.name = "com.example.mail.Compose"
        mail.applicationInfo = ApplicationInfo().apply { packageName = mail.packageName }
        val info = ResolveInfo().apply { activityInfo = mail }
        @Suppress("DEPRECATION") // the shadow's one way to answer for an intent without a manifest
        shadowOf(activity.packageManager).addResolveInfoForIntent(Intent(action).setType("text/plain"), info)
    }

    /** Runs the export from the main thread, as the screen does. */
    private fun export(export: ShareSheetLogExport): LogExportOutcome = runBlocking { export.export() }

    private fun uri(file: File): Uri = (intents.uri(file) as LogFileUri.Content).uri

    @Test
    fun the_share_sheet_opens_with_every_log_file_newest_first() {
        val rotated = logFile("gatuno.1.log", modified = 1_000)
        val current = logFile("gatuno.log", modified = 2_000)
        installReceiverOf(Intent.ACTION_SEND_MULTIPLE)

        val outcome = export(ShareSheetLogExport(activity))

        assertEquals(LogExportOutcome.Started, outcome)
        val chooser = shadowOf(activity).nextStartedActivity
        assertEquals(Intent.ACTION_CHOOSER, chooser.action)
        val share = requireNotNull(chooser.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java))
        assertEquals(Intent.ACTION_SEND_MULTIPLE, share.action)
        assertEquals(
            listOf(uri(current), uri(rotated)),
            share.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java),
        )
    }

    @Test
    fun no_app_that_can_receive_the_files_is_told_and_nothing_starts() {
        logFile("gatuno.log", modified = 1_000)

        val outcome = export(ShareSheetLogExport(activity))

        assertEquals(LogExportOutcome.NoReceiver, outcome)
        assertNull(shadowOf(activity).nextStartedActivity)
    }

    @Test
    fun a_share_sheet_that_cannot_start_is_no_receiver() {
        logFile("gatuno.log", modified = 1_000)
        installReceiverOf(Intent.ACTION_SEND)
        val refusing =
            object : ContextWrapper(activity) {
                override fun startActivity(intent: Intent) = throw ActivityNotFoundException()
            }

        assertEquals(LogExportOutcome.NoReceiver, export(ShareSheetLogExport(refusing, intents)))
    }

    @Test
    fun an_empty_log_directory_is_no_log_files_and_nothing_starts() {
        installReceiverOf(Intent.ACTION_SEND)
        installReceiverOf(Intent.ACTION_SEND_MULTIPLE)

        assertEquals(LogExportOutcome.NoLogFiles, export(ShareSheetLogExport(activity)))
        assertNull(shadowOf(activity).nextStartedActivity)
    }

    @Test
    fun a_refused_file_is_refused_and_nothing_starts() {
        logFile("gatuno.log", modified = 1_000)
        val refusing =
            object : LogFileIntents {
                override fun uri(file: File) = LogFileUri.Refused(file)

                override fun share(files: List<File>) = LogFileIntent.Refused(files.first())

                override fun view(file: File) = LogFileIntent.Refused(file)
            }

        assertEquals(LogExportOutcome.Refused, export(ShareSheetLogExport(activity, refusing)))
        assertNull(shadowOf(activity).nextStartedActivity)
    }

    @Test
    fun the_files_are_read_off_the_main_thread_and_the_share_sheet_starts_on_it() {
        logFile("gatuno.log", modified = 1_000)
        installReceiverOf(Intent.ACTION_SEND)
        val threads = mutableListOf<Thread>()
        val recording =
            object : LogFileIntents by intents {
                override fun share(files: List<File>): LogFileIntent {
                    threads += Thread.currentThread()
                    return intents.share(files)
                }
            }
        val starting =
            object : ContextWrapper(activity) {
                override fun startActivity(intent: Intent) {
                    threads += Thread.currentThread()
                }
            }
        val worker = Executors.newSingleThreadExecutor()
        try {
            val outcome = export(ShareSheetLogExport(starting, recording, worker.asCoroutineDispatcher()))

            assertEquals(LogExportOutcome.Started, outcome)
            assertEquals(2, threads.size)
            assertNotSame(Thread.currentThread(), threads[0])
            assertSame(Thread.currentThread(), threads[1])
        } finally {
            worker.shutdownNow()
        }
    }

    @Test
    fun a_directory_inside_the_log_directory_is_not_a_log_file() {
        File(logDirectory(activity), "nested").mkdirs()

        assertEquals(LogExportOutcome.NoLogFiles, export(ShareSheetLogExport(activity)))
    }
}
