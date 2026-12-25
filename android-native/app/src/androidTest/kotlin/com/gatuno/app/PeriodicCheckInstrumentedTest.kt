package com.gatuno.app

import android.content.Context
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.work.Configuration
import androidx.work.NetworkType
import androidx.work.WorkInfo
import androidx.work.WorkManager
import androidx.work.testing.WorkManagerTestInitHelper
import com.gatuno.app.background.PERIODIC_CHECK_WORK_NAME
import com.gatuno.app.background.applyPeriodicCheck
import com.gatuno.core.ffi.PeriodicCheck
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.TimeUnit

/**
 * The periodic check of new chapters as the system schedules it (`DOWN-C17`), on a device: the work
 * is scheduled while "periodic check wanted" is true and cancelled when it turns false. It does not
 * call the accessor of `Core`: that is the job of `HeadlessStartInstrumentedTest`, the one test of
 * the module that builds it. What the Worker does when signed out, with no server or offline is
 * Rust's, and its tests are in `tests/auto.rs` of `gatuno-downloads`.
 */
@RunWith(AndroidJUnit4::class)
class PeriodicCheckInstrumentedTest {
    private val context: Context = InstrumentationRegistry.getInstrumentation().targetContext

    @Before
    fun setUp() {
        WorkManagerTestInitHelper.initializeTestWorkManager(context, Configuration.Builder().build())
    }

    private fun live(): List<WorkInfo> =
        WorkManager
            .getInstance(context)
            .getWorkInfosForUniqueWork(PERIODIC_CHECK_WORK_NAME)
            .get()
            .filter { !it.state.isFinished }

    @Test
    fun theWorkIsScheduledEverySixHoursOnAConnectedNetworkWhileWanted() {
        applyPeriodicCheck(context, PeriodicCheck.NEEDED)

        val work = live().single()
        assertEquals(TimeUnit.HOURS.toMillis(6), work.periodicityInfo?.repeatIntervalMillis)
        assertEquals(NetworkType.CONNECTED, work.constraints.requiredNetworkType)
    }

    @Test
    fun theWorkIsCancelledWhenNoBookHasItOn() {
        applyPeriodicCheck(context, PeriodicCheck.NEEDED)

        applyPeriodicCheck(context, PeriodicCheck.NOT_NEEDED)

        assertEquals(emptyList<WorkInfo>(), live())
    }
}
