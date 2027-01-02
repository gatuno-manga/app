package com.gatuno.testing.fakes

import com.gatuno.core.ffi.DownloadsAction
import com.gatuno.core.ffi.DownloadsPage
import com.gatuno.core.ffi.DownloadsPageListener
import com.gatuno.core.ffi.DownloadsPageState
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ids.BookId

/**
 * A [DownloadsPage] with no Rust object behind it, over a [FakeScreenObject] a test reads (#986). Set
 * `script.state` to move the page to another state; `script.commands` has what was asked of it.
 */
open class FakeDownloadsPage(
    first: DownloadsPageState,
) : DownloadsPage(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): DownloadsPageState = script.state

    override fun subscribeState(listener: DownloadsPageListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun setSort(sort: DownloadsSort) = script.command<Unit>("setSort", sort)

    override fun arrange() = script.command<Unit>("arrange")

    override fun retry() = script.command<Unit>("retry")

    override fun actOnBook(
        bookId: BookId,
        action: DownloadsAction,
    ) = script.command<Unit>("actOnBook", bookId, action)

    override fun actOnAll(action: DownloadsAction) = script.command<Unit>("actOnAll", action)

    override fun dismissNotice() = script.command<Unit>("dismissNotice")

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/** A [com.gatuno.core.ffi.LibraryShelf] whose `openDownloads` always answers [page]. */
open class FakeLibraryObject(
    private val page: FakeDownloadsPage,
) : FakeLibrary() {
    override fun openDownloads(sort: DownloadsSort): DownloadsPage = page
}
