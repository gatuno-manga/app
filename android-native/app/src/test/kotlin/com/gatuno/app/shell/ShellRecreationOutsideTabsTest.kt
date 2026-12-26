package com.gatuno.app.shell

import android.os.Bundle
import android.os.Parcel
import androidx.activity.compose.setContent
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ids.ChapterId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * What the tabs hold is still there after the Activity is recreated any number of times under a
 * screen outside the tabs, which hides the tab area from the composition (#884).
 */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1400dp-h900dp")
internal class ShellRecreationOutsideTabsTest : ShellTest() {
    /**
     * What lives as long as the process. A new one is not a cleared one: nothing is told when a process
     * ends, and a cleared ViewModel of a stack entry takes the saved state of its screen with it.
     */
    private class Owner : ViewModelStoreOwner {
        override val viewModelStore = ViewModelStore()
    }

    private var viewModels = Owner()

    private fun start(width: Dp = ShellFixture.COMPACT) {
        val owner = viewModels
        compose.runOnUiThread {
            compose.activity.setContent {
                CompositionLocalProvider(LocalViewModelStoreOwner provides owner) { fixture.Shell(width) }
            }
        }
        compose.waitForIdle()
    }

    private fun recreate(
        times: Int,
        width: Dp = ShellFixture.COMPACT,
    ) = repeat(times) {
        val before = compose.activity
        compose.activityRule.scenario.recreate()
        assertTrue(before !== compose.activity)
        start(width)
        screen("Reader").assertIsDisplayed()
    }

    /** Recreates with the saved state alone: no ViewModel lives on, as when the process ended. */
    private fun endProcess(times: Int) =
        repeat(times) {
            viewModels = Owner()
            recreate(times = 1)
        }

    private fun scroll(name: String) {
        compose.onNodeWithTag("list $name").performScrollToIndex(LINE)
        compose.waitForIdle()
    }

    private fun assertScrolled(name: String) {
        compose.onNodeWithText("line $name $LINE").assertIsDisplayed()
    }

    /** Leaves a page with state in two tabs, and the reader over the second. */
    private fun fillTheTabs() {
        scroll("Home")
        open("Home", Destination.BookDetails(BOOK))
        scroll("BookDetails 0")
        tapTab("Library")
        open("Library", Destination.SettingsHub)
        compose.onNodeWithText("inc SettingsHub").performClick()
        open("SettingsHub", CHAPTER)
        screen("Reader").assertIsDisplayed()
    }

    private fun assertTheTabsAreAsLeft() {
        back()
        tab("Library").assertIsSelected()
        compose.onNodeWithText("count SettingsHub 1").assertIsDisplayed()
        back()
        screen("Library").assertIsDisplayed()
        tapTab("Home")
        assertScrolled("BookDetails 0")
        back()
        assertScrolled("Home")
    }

    private fun savedSize(): Int {
        val saved = Bundle()
        compose.runOnUiThread {
            InstrumentationRegistry.getInstrumentation().callActivityOnSaveInstanceState(compose.activity, saved)
        }
        val parcel = Parcel.obtain()
        parcel.writeBundle(saved)
        return parcel.dataSize().also { parcel.recycle() }
    }

    @Test
    fun every_tab_is_as_left_after_one_recreation() {
        start()
        fillTheTabs()
        recreate(times = 1)
        assertTheTabsAreAsLeft()
    }

    @Test
    fun every_tab_is_as_left_after_two_recreations() {
        start()
        fillTheTabs()
        recreate(times = 2)
        assertTheTabsAreAsLeft()
    }

    @Test
    fun every_tab_is_as_left_after_three_recreations() {
        start()
        fillTheTabs()
        recreate(times = 3)
        assertTheTabsAreAsLeft()
    }

    @Test
    fun every_tab_is_as_left_after_the_process_ended_twice() {
        start()
        fillTheTabs()
        endProcess(times = 2)
        assertTheTabsAreAsLeft()
    }

    @Test
    fun every_tab_is_as_left_after_two_recreations_and_the_end_of_the_process() {
        start()
        fillTheTabs()
        recreate(times = 2)
        endProcess(times = 1)
        assertTheTabsAreAsLeft()
    }

    @Test
    fun the_page_chosen_in_the_settings_panes_is_kept_with_its_state() {
        start(EXPANDED)
        open("Home", Destination.SettingsHub)
        compose.onNodeWithText("row AppLock").performClick()
        compose.waitForIdle()
        scroll("AppLock")
        scroll("SettingsHub")
        open("AppLock", CHAPTER)

        recreate(times = 3, EXPANDED)
        back()

        assertScrolled("AppLock")
        assertScrolled("SettingsHub")
        compose.onNodeWithText("row AppLock").assertIsSelected()
    }

    @Test
    fun the_tabs_are_as_left_after_recreations_under_the_lock_cover() {
        start()
        fillTheTabs()
        tell(NAV.copy(cover = Cover.LOCKED))
        repeat(2) {
            compose.activityRule.scenario.recreate()
            start()
        }

        tell(NAV)

        screen("Reader").assertIsDisplayed()
        assertTheTabsAreAsLeft()
    }

    @Test
    fun a_page_of_a_session_that_ended_is_not_brought_back_for_the_next_user() {
        start()
        open("Home", Destination.RequestsList)
        tapTab("Library")
        open("Library", Destination.Profile)
        open("Profile", CHAPTER)
        recreate(times = 1)

        // Both happen over the reader: the tab area is not composed, but its stacks are swept.
        tell(NAV.copy(standing = SIGNED_OUT))
        tell(NAV)
        back()

        screen("Library").assertIsDisplayed()
        tapTab("Home")
        screen("Home").assertIsDisplayed()
        screen("Profile").assertDoesNotExist()
        screen("RequestsList").assertDoesNotExist()
    }

    @Test
    fun the_screens_of_the_tabs_are_not_composed_and_the_saved_state_does_not_grow() {
        start()
        fillTheTabs()
        recreate(times = 1)
        val size = savedSize()
        fixture.screens.composed.clear()

        recreate(times = 4)

        assertEquals(setOf("Reader"), fixture.screens.composed.toSet())
        assertEquals(size, savedSize())
    }

    private companion object {
        const val LINE = 30
        val EXPANDED = 900.dp
        val CHAPTER = Destination.Reader(ChapterId("123e4567-e89b-12d3-a456-426614174000"), 0u)
    }
}
