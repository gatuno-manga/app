package com.gatuno.featureapi.screen

import android.os.Process
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Test
import org.junit.runner.RunWith

/** Throwaway: shows that CI goes red. Not to be merged. */
@RunWith(AndroidJUnit4::class)
class RedCheckInstrumentedTest {
    @Test
    fun aTestThatKillsItsProcess() = Process.killProcess(Process.myPid())
}
