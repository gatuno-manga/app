package com.gatuno.app

import android.app.Activity
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.device.ResumedActivityHolder
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test
import org.junit.runner.RunWith

/** The holder as the application class registers it: nothing at process start, then the Activity. */
@RunWith(AndroidJUnit4::class)
class ResumedActivityHolderInstrumentedTest {
    @Test
    fun theApplicationRegistersTheHolderAndNoActivityIsHeldBeforeOneResumes() {
        val application = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext
        assertNotNull(application as? GatunoApplication)
        // The state of a process a Worker started: the application exists and no Activity does.
        assertNull(ResumedActivityHolder.current())
    }

    @Test
    fun theResumedActivityIsHeldAndGoneOnceItIsDestroyed() {
        val scenario = ActivityScenario.launch(MainActivity::class.java)
        var held: Activity? = null
        var activity: Activity? = null
        scenario.onActivity {
            held = ResumedActivityHolder.current()
            activity = it
        }
        assertSame(activity, held)
        scenario.close()
        assertNull(ResumedActivityHolder.current())
    }
}
