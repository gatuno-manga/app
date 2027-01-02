package com.gatuno.app.background

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.work.Configuration
import androidx.work.WorkInfo
import androidx.work.WorkManager
import androidx.work.testing.SynchronousExecutor
import androidx.work.testing.WorkManagerTestInitHelper
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.util.concurrent.TimeUnit

/** The work that starts the process which takes over from one that ends itself (#924). */
@RunWith(RobolectricTestRunner::class)
class RestartWorkTest {
    private val context: Context = ApplicationProvider.getApplicationContext()

    @Before
    fun setUp() {
        WorkManagerTestInitHelper.initializeTestWorkManager(
            context,
            Configuration.Builder().setExecutor(SynchronousExecutor()).build(),
        )
    }

    /** A work with no delay would run in the process that is about to end, and start none. */
    @Test
    fun `it is saved as a run of the queue that waits for the process to be gone`() =
        runTest {
            resumeDownloadsAfterRestart(context)
            resumeDownloadsAfterRestart(context)

            val work =
                WorkManager
                    .getInstance(context)
                    .getWorkInfosForUniqueWorkFlow(RESTART_WORK_NAME)
                    .first()
                    .single()
            assertEquals(WorkInfo.State.ENQUEUED, work.state)
            assertEquals(TimeUnit.SECONDS.toMillis(RESTART_DELAY_SECONDS), work.initialDelayMillis)
            assertEquals(true, DownloadsWorker::class.java.name in work.tags)
        }
}
