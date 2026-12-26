package com.gatuno.app

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** Throwaway: shows that CI goes red. Not to be merged. */
@RunWith(AndroidJUnit4::class)
class RedCheckInstrumentedTest {
    @Test
    fun anAssertionThatFails() = assertEquals("red check of :app", 1, 2)
}
