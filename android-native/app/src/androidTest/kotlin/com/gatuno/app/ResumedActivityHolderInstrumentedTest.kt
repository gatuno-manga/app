package com.gatuno.app

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.device.ResumedActivityHolder
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The holder as the application class registers it: nothing at process start. The Activity it
 * holds once one resumes is in [HeadlessStartInstrumentedTest], the one test of this module
 * that starts the Activity: every test here runs in one process, and that one needs a process
 * in which no Activity has built `Core` yet.
 */
@RunWith(AndroidJUnit4::class)
class ResumedActivityHolderInstrumentedTest {
    @Test
    fun theApplicationRegistersTheHolderAndNoActivityIsHeldBeforeOneResumes() {
        val application = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext
        assertNotNull(application as? GatunoApplication)
        // The state of a process a Worker started: the application exists and no Activity does.
        assertNull(ResumedActivityHolder.current())
    }
}
