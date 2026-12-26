package com.gatuno.app.background

import android.content.Context
import android.content.res.Configuration
import androidx.test.core.app.ApplicationProvider
import com.gatuno.app.R
import com.gatuno.core.ffi.QueueOutcome
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.util.Locale

/** `DOWN-A3`: the notification texts are string resources of `:app`, read in both locales. */
@RunWith(RobolectricTestRunner::class)
class DownloadsTextTest {
    private fun localized(tag: String): Context {
        val base = ApplicationProvider.getApplicationContext<Context>()
        val configuration = Configuration(base.resources.configuration).apply { setLocale(Locale.forLanguageTag(tag)) }
        return base.createConfigurationContext(configuration)
    }

    private val everyText =
        listOf(
            R.string.app_downloads_channel_name,
            R.string.app_downloads_notification_cancel,
            R.string.app_downloads_notification_running_title,
            R.string.app_downloads_notification_running_body,
            R.string.app_downloads_notification_complete_title,
            R.string.app_downloads_notification_complete_body,
            R.string.app_downloads_notification_error_title,
            R.string.app_downloads_notification_error_body,
        )

    @Test
    fun every_text_is_defined_in_english_and_portuguese() {
        val english = localized("en")
        val portuguese = localized("pt")
        everyText.forEach { id ->
            assertNotEquals("empty in en: $id", "", english.getString(id, 1, 2))
            assertNotEquals("empty in pt: $id", "", portuguese.getString(id, 1, 2))
        }
    }

    @Test
    fun the_running_text_counts_files_in_both_locales() {
        assertEquals("3 of 8 files", localized("en").getString(R.string.app_downloads_notification_running_body, 3, 8))
        assertEquals(
            "3 de 8 arquivos",
            localized("pt").getString(R.string.app_downloads_notification_running_body, 3, 8),
        )
    }

    @Test
    fun the_finished_and_failed_texts_count_chapters_in_both_locales() {
        val texts =
            listOf("en", "pt").map { tag ->
                listOf(DownloadsText.Finished(2), DownloadsText.Failed(1, 3)).map { it.body(localized(tag)) }
            }
        assertEquals(listOf("2 chapters downloaded", "1 of 3 chapters failed"), texts[0])
        assertEquals(listOf("2 capítulos baixados", "1 de 3 capítulos falharam"), texts[1])
    }

    @Test
    fun the_titles_differ_between_the_locales_except_the_channel_name() {
        val titles =
            listOf(
                R.string.app_downloads_notification_running_title,
                R.string.app_downloads_notification_complete_title,
                R.string.app_downloads_notification_error_title,
            )
        titles.forEach { id -> assertNotEquals(localized("en").getString(id), localized("pt").getString(id)) }
    }

    @Test
    fun a_queue_with_active_chapters_is_running_and_counts_files() {
        assertEquals(
            DownloadsText.Running(3, 8),
            summary(active = 2u).copy(filesFinished = 3u, filesPlanned = 8u).text(),
        )
    }

    @Test
    fun the_outcome_of_a_run_is_the_text_it_leaves_and_an_empty_one_leaves_none() {
        assertEquals(DownloadsText.Failed(1, 3), QueueOutcome.SomeFailed(failed = 1u, total = 3u).text())
        assertEquals(DownloadsText.Finished(2), QueueOutcome.Downloaded(chapters = 2u).text())
        assertNull(QueueOutcome.Empty.text())
    }
}
