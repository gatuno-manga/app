package com.gatuno.app.logs

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.content.FileProvider
import androidx.test.core.app.ApplicationProvider
import com.gatuno.app.R
import com.gatuno.app.forgetFileProviderDirectories
import com.gatuno.core.config.StoragePaths
import com.gatuno.core.logs.LogFileIntent
import com.gatuno.core.logs.LogFileUri
import com.gatuno.core.logs.ProviderLogFileIntents
import com.gatuno.core.logs.logDirectory
import com.gatuno.core.logs.logFileAuthority
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.xmlpull.v1.XmlPullParser
import java.io.File

/**
 * The helper of `:core` over the provider this module declares. It is here because the provider
 * is in the manifest of `:app`: in `:core` or in a feature module no provider is found. This is
 * the one place that asserts the URIs and the read grant, for the init-error screen and for the
 * log export of settings (#425).
 */
@RunWith(RobolectricTestRunner::class)
class LogFileIntentsTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val intents = ProviderLogFileIntents(context)
    private val authority = "${context.packageName}.logs"

    @Before
    fun setUp() = forgetFileProviderDirectories()

    private fun logFile(name: String): File {
        val directory = logDirectory(context)
        directory.mkdirs()
        return File(directory, name).apply { writeText(name) }
    }

    /** A file under the app's storage root that is not in the log directory. */
    private fun outside(path: String): File =
        File(context.noBackupFilesDir, path).apply {
            parentFile?.mkdirs()
            writeText("secret")
        }

    private fun uri(file: File): Uri = (intents.uri(file) as LogFileUri.Content).uri

    private fun built(answer: LogFileIntent): Intent = (answer as LogFileIntent.Built).intent

    private fun assertReadOnly(intent: Intent) {
        assertTrue(intent.flags and Intent.FLAG_GRANT_READ_URI_PERMISSION != 0)
        val more =
            Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION or
                Intent.FLAG_GRANT_PREFIX_URI_PERMISSION
        assertEquals(0, intent.flags and more)
    }

    private fun clipUris(intent: Intent): List<Uri> {
        val clip = requireNotNull(intent.clipData)
        return List(clip.itemCount) { clip.getItemAt(it).uri }
    }

    @Test
    fun the_manifest_declares_the_provider_with_its_own_class_and_authority_not_exported() {
        val provider = requireNotNull(context.packageManager.resolveContentProvider(authority, 0))

        assertEquals(LogFileProvider::class.java.name, provider.name)
        assertEquals(authority, logFileAuthority(context))
        assertFalse(provider.exported)
        assertTrue(provider.grantUriPermissions)
        assertTrue(FileProvider::class.java.isAssignableFrom(LogFileProvider::class.java))
    }

    @Test
    fun the_paths_file_names_the_log_directory_only() {
        val parser = context.resources.getXml(R.xml.log_file_paths)
        val paths = mutableListOf<String>()
        while (parser.next() != XmlPullParser.END_DOCUMENT) {
            if (parser.eventType != XmlPullParser.START_TAG || parser.name == "paths") continue
            paths += "${parser.name}:${parser.getAttributeValue(null, "path")}"
        }

        assertEquals(listOf("files-path:../no_backup/gatuno/logs/"), paths)
        // What the entry resolves to is the log directory of the config record.
        val resolved = File(context.filesDir, "../no_backup/gatuno/logs/").canonicalFile
        assertEquals(File(StoragePaths.under(context.noBackupFilesDir).logDir.value).canonicalFile, resolved)
    }

    @Test
    fun a_file_in_the_log_directory_gets_a_content_uri_of_the_provider() {
        val uri = uri(logFile("gatuno.log"))

        assertEquals("content", uri.scheme)
        assertEquals(authority, uri.authority)
        assertEquals("gatuno.log", uri.lastPathSegment)
    }

    @Test
    fun the_provider_serves_the_file_behind_the_uri() {
        val uri = uri(logFile("gatuno.log"))

        val text = context.contentResolver.openInputStream(uri)?.use { it.readBytes().decodeToString() }

        assertEquals("gatuno.log", text)
    }

    @Test
    fun the_share_intent_of_one_file_sends_its_uri_with_the_read_grant_only() {
        val file = logFile("gatuno.log")

        val intent = built(intents.share(listOf(file)))

        assertEquals(Intent.ACTION_SEND, intent.action)
        assertEquals("text/plain", intent.type)
        assertEquals(uri(file), intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java))
        assertEquals(listOf(uri(file)), clipUris(intent))
        assertReadOnly(intent)
    }

    @Test
    fun the_share_intent_of_several_files_sends_every_uri_in_order_with_the_read_grant_only() {
        val files = listOf(logFile("gatuno.log"), logFile("gatuno.1.log"))
        val uris = files.map { uri(it) }

        val intent = built(intents.share(files))

        assertEquals(Intent.ACTION_SEND_MULTIPLE, intent.action)
        assertEquals("text/plain", intent.type)
        assertEquals(uris, intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java))
        assertEquals(uris, clipUris(intent))
        assertTrue(uris.all { it.authority == authority && it.scheme == "content" })
        assertReadOnly(intent)
    }

    @Test
    fun the_view_intent_opens_the_uri_as_text_with_the_read_grant_only() {
        val file = logFile("gatuno.log")

        val intent = built(intents.view(file))

        assertEquals(Intent.ACTION_VIEW, intent.action)
        assertEquals(uri(file), intent.data)
        assertEquals(authority, intent.data?.authority)
        assertEquals("text/plain", intent.type)
        assertEquals(listOf(uri(file)), clipUris(intent))
        assertReadOnly(intent)
    }

    @Test
    fun a_file_outside_the_log_directory_gets_no_uri() {
        val outsiders =
            listOf(
                outside("gatuno/store/gatuno.db"),
                outside("gatuno/boot/bootstrap.json"),
                outside("gatuno/logs.trash/gatuno.log"),
                outside("gatuno/logs-old/gatuno.log"),
                File(logDirectory(context), "../settings/settings.json"),
                File(context.filesDir, "gatuno.log"),
                logDirectory(context),
            )

        for (file in outsiders) {
            assertEquals(file.path, LogFileUri.Refused(file), intents.uri(file))
            assertEquals(file.path, LogFileIntent.Refused(file), intents.view(file))
            assertEquals(file.path, LogFileIntent.Refused(file), intents.share(listOf(logFile("gatuno.log"), file)))
        }
    }

    @Test
    fun the_provider_itself_refuses_a_file_outside_the_log_directory() {
        val file = outside("gatuno/store/gatuno.db")

        assertThrows(IllegalArgumentException::class.java) { FileProvider.getUriForFile(context, authority, file) }
        assertNotNull(FileProvider.getUriForFile(context, authority, logFile("gatuno.log")))
    }

    @Test
    fun a_link_in_the_log_directory_to_a_file_outside_gets_no_uri() {
        val target = outside("gatuno/store/gatuno.db")
        val link = File(logDirectory(context).apply { mkdirs() }, "link.log")
        java.nio.file.Files
            .createSymbolicLink(link.toPath(), target.toPath())

        assertEquals(LogFileUri.Refused(link), intents.uri(link))
    }

    @Test
    fun sharing_no_file_builds_nothing() {
        assertEquals(LogFileIntent.NoFiles, intents.share(emptyList()))
    }
}
