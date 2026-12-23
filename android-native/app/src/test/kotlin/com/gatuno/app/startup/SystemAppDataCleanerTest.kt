package com.gatuno.app.startup

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class SystemAppDataCleanerTest {
    @Test
    fun the_system_is_asked_to_clear_the_data_and_its_answer_is_the_outcome() {
        val context = ApplicationProvider.getApplicationContext<Context>()

        assertEquals(ClearOutcome.Accepted, SystemAppDataCleaner(context).clear())
    }
}
