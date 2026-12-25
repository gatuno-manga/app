package com.gatuno.features.browse

import com.gatuno.core.ffi.BrowseFilterDraft
import com.gatuno.core.ffi.BrowseFilterOptions
import com.gatuno.core.ffi.BrowseFilterSheet
import com.gatuno.core.ffi.BrowseFocus
import com.gatuno.core.ffi.BrowseLaunch
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ProfileSummaryListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.featureapi.route.BrowseRoute
import com.gatuno.featureapi.route.BrowseSortRoute
import com.gatuno.featureapi.route.LaunchFocusRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeAccount
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

/** The ViewModel of the books list: it bridges the object, closes it and keeps what opens it again. */
@RunWith(RobolectricTestRunner::class)
class BrowseViewModelTest {
    private val fixture = BrowseFixture()

    private fun viewModel(route: BrowseRoute = BrowseRoute()) =
        BrowseViewModel(fixture.core, screenInputsOf(route)).also { ShadowLooper.idleMainLooper() }

    @Test
    fun `it shows the state of the object, first and after each change`() {
        val model = viewModel()
        assertEquals(3, model.state.value.books.size)

        fixture.state = listed(5)
        ShadowLooper.idleMainLooper()

        assertEquals(5, model.state.value.books.size)
    }

    @Test
    fun `it closes the object and ends every subscription when the entry leaves the back stack`() {
        val model = viewModel()

        assertClosesItsHandles(model, fixture.screen.script)

        assertEquals(0, fixture.account.script.subscriptionCount)
        model.send(BooksCommand.Refresh)
        ShadowLooper.idleMainLooper()
        assertEquals(emptyList<String>(), fixture.commands)
    }

    @Test
    fun `the tab with no launch intent opens with none`() {
        viewModel()

        assertEquals(listOf<BrowseLaunch?>(null), fixture.browse.opened)
        assertEquals(emptyList<String>(), fixture.commands)
    }

    @Test
    fun `after process death the list opens on the same search and sort and asks for no focus`() {
        val inputs = screenInputsOf(BrowseRoute(LaunchFocusRoute.SEARCH, BrowseSortRoute.UPDATED_NEWEST))
        val model = BrowseViewModel(fixture.core, inputs)
        val launch = fixture.browse.opened.single()
        assertEquals(BrowseFocus.SEARCH to BrowseListSort.UPDATED_NEWEST, launch?.focus to launch?.sort)
        model.send(BooksCommand.FocusTaken(1u))
        model.send(BooksCommand.Search("akira"))
        model.send(BooksCommand.SortBy(BrowseListSort.TITLE_ASCENDING))

        val again = BrowseViewModel(fixture.core, inputs)

        val reopened = fixture.browse.opened.last()
        assertEquals(null to BrowseListSort.TITLE_ASCENDING, reopened?.focus to reopened?.sort)
        assertEquals("akira", fixture.lastOf("search"))
        assertEquals("akira", again.openingSearch)
    }

    @Test
    fun `a focus that was not given yet is asked for again, and a cleared search is not`() {
        val inputs = screenInputsOf(BrowseRoute(LaunchFocusRoute.SEARCH))
        val model = BrowseViewModel(fixture.core, inputs)
        model.send(BooksCommand.Search("a"))
        model.send(BooksCommand.Search(""))

        BrowseViewModel(fixture.core, inputs)

        assertEquals(
            BrowseFocus.SEARCH,
            fixture.browse.opened
                .last()
                ?.focus,
        )
        assertEquals(emptyList<String>(), fixture.commands)
    }

    @Test
    fun `a core that refuses the profile leaves the list working`() {
        fixture.core.account =
            object : FakeAccount() {
                override fun subscribeProfileSummary(listener: ProfileSummaryListener): Subscription =
                    throw ErrorCode.ChangingServer()
            }
        val model = viewModel()

        assertNull(model.profile.value)
        assertEquals(3, model.state.value.books.size)
    }

    /** Runs the main thread until [done], for what another thread answers. */
    private fun waitFor(done: () -> Boolean) {
        repeat(WAITS) {
            ShadowLooper.idleMainLooper()
            if (done()) return
            Thread.sleep(WAIT_MS)
        }
        error("not in time")
    }

    private fun open(
        revision: Int,
        tags: BrowseFilterOptions,
        draft: BrowseFilterDraft = EmptyDraft,
    ) = listed(3).copy(filterSheet = sheet(draft, tags).copy(optionsRevision = revision.toULong()))

    private fun sheetOf(model: BrowseViewModel): BrowseFilterSheet? = model.state.value.filterSheet

    @Test
    fun `the options are read once and are in every state of their revision`() {
        val model = viewModel()
        fixture.state = open(1, options("Drama"))
        waitFor { sheetOf(model)?.tags == options("Drama") }

        val edited = EmptyDraft.copy(includedTags = listOf("id Drama"))
        fixture.state = open(1, options("Drama"), edited)
        waitFor { sheetOf(model)?.draft == edited }

        assertEquals(options("Drama"), sheetOf(model)?.tags)
        assertEquals(1, fixture.screen.optionReads)
    }

    @Test
    fun `the options are read again when they change, and are gone with the sheet`() {
        val model = viewModel()
        fixture.state = open(1, options("Drama"))
        waitFor { sheetOf(model) != null }

        fixture.state = open(2, options("Drama", "Gore"))
        waitFor { sheetOf(model)?.tags == options("Drama", "Gore") }
        assertEquals(2, fixture.screen.optionReads)

        fixture.state = listed(3)
        waitFor { sheetOf(model) == null }
    }

    private companion object {
        const val WAITS = 200
        const val WAIT_MS = 10L
    }
}
