package com.gatuno.featureapi

import com.gatuno.core.ffi.BrowseSort
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.LaunchFocus
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ids.BookId
import com.gatuno.core.ids.ChapterId
import com.gatuno.featureapi.slot.FeatureSlot
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.util.ServiceLoader

/**
 * Runs in every feature module (the convention plugin adds this directory to its test
 * source set), so a new feature gets the contract checked without writing a test.
 */
@RunWith(RobolectricTestRunner::class)
class FeatureEntryContractTest {
    private val moduleId = requireNotNull(System.getProperty("gatuno.feature.id"))

    private val registry =
        FeatureRegistry(ServiceLoader.load(FeatureEntry::class.java, javaClass.classLoader))

    private val id = "123e4567-e89b-12d3-a456-426614174000"

    /** One destination per variant, with an input of each kind. */
    private val destinations =
        listOf(
            Destination.Home,
            Destination.Library,
            Destination.Browse(LaunchIntent(LaunchFocus.SEARCH, BrowseSort.TITLE_ASCENDING)),
            Destination.BookDetails(BookId(id)),
            Destination.Reader(ChapterId(id), 3u),
            Destination.SignIn(ReturnTarget.BookDetails(BookId(id))),
            Destination.SignUp(null),
            Destination.MfaChallenge(ReturnTarget.Profile),
            Destination.SettingsHub,
            Destination.Appearance,
            Destination.Reading,
            Destination.DownloadRules,
            Destination.AppLock,
            Destination.MfaSettings,
            Destination.Profile,
            Destination.Certificates,
            Destination.About,
            Destination.RequestsList,
            Destination.RequestForm,
            Destination.Welcome,
            Destination.Failure,
        )

    @Test
    fun the_module_registers_exactly_one_entry_named_after_its_directory() {
        assertEquals(listOf(moduleId), registry.ids)
    }

    @Test
    fun the_entry_answers_a_screen_or_no_screen_for_every_destination_without_throwing() {
        val entry = registry.entries.single()
        destinations.forEach { entry.screen(it) }
    }

    @Test
    fun the_entry_answers_a_composable_or_none_for_every_slot_without_throwing() {
        val entry = registry.entries.single()
        FeatureSlot.entries.forEach { entry.slot(it) }
    }
}
