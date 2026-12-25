package com.gatuno.testing.fakes

import com.gatuno.core.ffi.BrowseActiveFilter
import com.gatuno.core.ffi.BrowseFilterEdit
import com.gatuno.core.ffi.BrowseFilterLists
import com.gatuno.core.ffi.BrowseFilterOptions
import com.gatuno.core.ffi.BrowseLaunch
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.core.ffi.BrowseScreen
import com.gatuno.core.ffi.BrowseState
import com.gatuno.core.ffi.BrowseStateListener
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.Subscription
import java.util.concurrent.atomic.AtomicInteger

/**
 * A [BrowseScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#446). Set
 * `script.state` to move the list to another state; `script.commands` has every command by the
 * name of its method, and `script.closed` tells the ViewModel closed it.
 */
@Suppress("TooManyFunctions") // one per command, mirroring `BrowseScreen`
open class FakeBrowseScreen(
    first: BrowseState,
) : BrowseScreen(NoHandle) {
    val script = FakeScreenObject(first)
    private val reads = AtomicInteger(0)

    override fun state(): BrowseState = script.state

    override fun subscribeState(listener: BrowseStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun subscribeStateWithoutOptions(listener: BrowseStateListener): Subscription =
        script.subscribe({ listener.value(it.withoutOptions()) }, listener::closed)

    /** How many times the lists of the filter sheet were asked for. */
    val optionReads: Int get() = reads.get()

    override fun filterOptions(): BrowseFilterLists? {
        val lists = script.state.filterSheet?.let { BrowseFilterLists(it.optionsRevision, it.tags, it.authors) }
        reads.incrementAndGet()
        return lists
    }

    override fun search(text: String) = script.command<Unit>("search", text)

    override fun sort(sort: BrowseListSort) = script.command<Unit>("sort", sort)

    override fun loadMore() = script.command<Unit>("loadMore")

    override fun refresh() = script.command<Unit>("refresh")

    override fun retry() = script.command<Unit>("retry")

    override fun openFilters() = script.command<Unit>("openFilters")

    override fun editFilter(edit: BrowseFilterEdit) = script.command<Unit>("editFilter", edit)

    override fun clearFilters() = script.command<Unit>("clearFilters")

    override fun cancelFilters() = script.command<Unit>("cancelFilters")

    override fun applyFilters() = script.command<Unit>("applyFilters")

    override fun removeFilter(active: BrowseActiveFilter) = script.command<Unit>("removeFilter", active)

    override fun retryFilterOptions() = script.command<Unit>("retryFilterOptions")

    override fun setLayout(mode: BrowseLayoutMode) = script.command<Unit>("setLayout", mode)

    override fun setColumns(columns: UInt) = script.command<Unit>("setColumns", columns)

    override fun launch(launch: BrowseLaunch) = script.command<Unit>("launch", launch)

    override fun focusTaken(nonce: ULong) = script.command<Unit>("focusTaken", nonce)

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/** As the core tells it: a list that is ready is left empty. */
private fun BrowseState.withoutOptions(): BrowseState =
    copy(filterSheet = filterSheet?.let { it.copy(tags = it.tags.emptied(), authors = it.authors.emptied()) })

private fun BrowseFilterOptions.emptied(): BrowseFilterOptions =
    if (this is BrowseFilterOptions.Ready) BrowseFilterOptions.Ready(emptyList()) else this

/**
 * A [com.gatuno.core.ffi.Browse] whose `open` answers a new [FakeBrowseScreen] in [first] for each
 * call, and notes the launch intent it was opened with. Set [first] to have the next one, as after
 * process death, open in another state.
 */
open class FakeBrowseObject(
    var first: BrowseState,
) : FakeBrowse() {
    private val created = mutableListOf<FakeBrowseScreen>()
    private val launches = mutableListOf<BrowseLaunch?>()

    /** Every screen object that was opened, in order. */
    val screens: List<FakeBrowseScreen> get() = synchronized(this) { created.toList() }

    /** The launch intent of each `open`, in order. */
    val opened: List<BrowseLaunch?> get() = synchronized(this) { launches.toList() }

    override fun open(
        launch: BrowseLaunch?,
        appliedLaunch: ULong?,
    ): BrowseScreen =
        synchronized(this) {
            launches += launch
            FakeBrowseScreen(first).also { created += it }
        }
}
