package com.gatuno.testing.fakes

import com.gatuno.core.ffi.AutomaticDownload
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsOrder
import com.gatuno.core.ffi.BookDetailsScreen
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.BookDetailsStateListener
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ids.BookId
import com.gatuno.core.ids.ChapterId
import com.gatuno.core.ids.UserId

/**
 * A [BookDetailsScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#450). Set
 * `script.state` to move the book to another state; `script.commands` has every command by the name of
 * its method, and `script.closed` tells the ViewModel closed it.
 */
@Suppress("TooManyFunctions") // one per command, mirroring `BookDetailsScreen`
open class FakeBookDetailsScreen(
    first: BookDetailsState,
) : BookDetailsScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): BookDetailsState = script.state

    override fun subscribeState(listener: BookDetailsStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun loadMore() = script.command<Unit>("loadMore")

    override fun setOrder(order: BookDetailsOrder) = script.command<Unit>("setOrder", order)

    override fun retry() = script.command<Unit>("retry")

    override fun actOnChapter(
        chapterId: ChapterId,
        action: BookDetailsAction,
    ) = script.command<Unit>("actOnChapter", chapterId, action)

    override fun actOnSelection(action: BookDetailsAction) = script.command<Unit>("actOnSelection", action)

    override fun actOnBook(action: BookDetailsAction) = script.command<Unit>("actOnBook", action)

    override fun setAutomaticDownload(setting: AutomaticDownload) =
        script.command<Unit>("setAutomaticDownload", setting)

    override fun startSelection(first: ChapterId?) = script.command<Unit>("startSelection", first)

    override fun toggleSelected(chapterId: ChapterId) = script.command<Unit>("toggleSelected", chapterId)

    override fun setLanguage(language: String?) = script.command<Unit>("setLanguage", language)

    override fun toggleGroup(chapterId: ChapterId) = script.command<Unit>("toggleGroup", chapterId)

    override fun selectAll() = script.command<Unit>("selectAll")

    override fun clearSelection() = script.command<Unit>("clearSelection")

    override fun dismissNotice() = script.command<Unit>("dismissNotice")

    /** Whose selection the object says it is; null for a guest. */
    var owner: UserId? = null

    override fun selectionOwner(): UserId? = owner

    override fun restoreSelection(
        owner: UserId?,
        chapters: List<ChapterId>,
    ) = script.command<Unit>("restoreSelection", owner, chapters)

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/**
 * A [com.gatuno.core.ffi.BookDetails] whose `open` answers a new [FakeBookDetailsScreen] in [first] for
 * each call, and notes the book it was asked for. Set [refusal] to make it refuse as the gate does.
 */
open class FakeBookDetailsObject(
    var first: BookDetailsState,
) : FakeBookDetails() {
    private val created = mutableListOf<FakeBookDetailsScreen>()
    private val books = mutableListOf<BookId>()
    var refusal: Exception? = null

    /** Every screen object that was opened, in order. */
    val screens: List<FakeBookDetailsScreen> get() = synchronized(this) { created.toList() }

    /** The book of each `open`, in order. */
    val opened: List<BookId> get() = synchronized(this) { books.toList() }

    override fun open(bookId: BookId): BookDetailsScreen =
        synchronized(this) {
            refusal?.let { throw it }
            books += bookId
            FakeBookDetailsScreen(first).also { created += it }
        }
}
