package com.gatuno.app.background

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.work.Configuration
import androidx.work.NetworkType
import androidx.work.WorkInfo
import androidx.work.WorkManager
import androidx.work.testing.WorkManagerTestInitHelper
import com.gatuno.app.startup.FakeCoreStart
import com.gatuno.core.ffi.InitException
import com.gatuno.core.ffi.PeriodicCheck
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.util.concurrent.TimeUnit

/** The periodic work is scheduled while some book has automatic download on, and cancelled when none has. */
@RunWith(RobolectricTestRunner::class)
class PeriodicCheckSchedulerTest {
    private val context: Context = ApplicationProvider.getApplicationContext()

    @Before
    fun setUp() {
        WorkManagerTestInitHelper.initializeTestWorkManager(context, Configuration.Builder().build())
    }

    private fun works(): List<WorkInfo> =
        WorkManager.getInstance(context).getWorkInfosForUniqueWork(PERIODIC_CHECK_WORK_NAME).get()

    private fun live(): List<WorkInfo> = works().filter { !it.state.isFinished }

    @Test
    fun it_is_one_unique_periodic_work_every_6_hours_on_a_connected_network_with_no_input() {
        applyPeriodicCheck(context, PeriodicCheck.NEEDED)
        applyPeriodicCheck(context, PeriodicCheck.NEEDED)

        val work = live().single()
        assertEquals(WorkInfo.State.ENQUEUED, work.state)
        assertEquals(TimeUnit.HOURS.toMillis(6), work.periodicityInfo?.repeatIntervalMillis)
        assertEquals(NetworkType.CONNECTED, work.constraints.requiredNetworkType)
        assertTrue(work.tags.any { it == PeriodicCheckWorker::class.java.name })
    }

    @Test
    fun it_is_cancelled_when_no_book_has_it_on() {
        applyPeriodicCheck(context, PeriodicCheck.NEEDED)

        applyPeriodicCheck(context, PeriodicCheck.NOT_NEEDED)

        assertEquals(emptyList<WorkInfo>(), live())
    }

    @Test
    fun the_watcher_follows_the_value_and_a_failed_init_ends_it() =
        runTest(UnconfinedTestDispatcher()) {
            val downloads = ScriptedDownloads()
            val start = FakeCoreStart()
            start.answer(CoreInit.Ready(FakeCore().also { it.downloads = downloads }))
            val applied = mutableListOf<PeriodicCheck>()
            val watching = launch { PeriodicCheckWatcher(start) { applied += it }.watch() }

            val listener = downloads.periodicListeners.single()
            listener.value(PeriodicCheck.NEEDED)
            listener.value(PeriodicCheck.NEEDED)
            listener.value(PeriodicCheck.NOT_NEEDED)

            assertEquals(listOf(PeriodicCheck.NOT_NEEDED, PeriodicCheck.NEEDED, PeriodicCheck.NOT_NEEDED), applied)
            watching.cancel()

            val failing = FakeCoreStart().also { it.answer(CoreInit.Failed(InitException.StorageUnavailable())) }
            PeriodicCheckWatcher(failing) { applied += it }.watch()
            assertEquals(3, applied.size)
        }
}
