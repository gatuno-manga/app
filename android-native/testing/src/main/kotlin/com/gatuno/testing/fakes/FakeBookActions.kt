package com.gatuno.testing.fakes

import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.AuthStateListener
import com.gatuno.core.ffi.BookDownload
import com.gatuno.core.ffi.BookToDownload
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.GlobalState
import com.gatuno.core.ffi.GlobalStateListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ids.UserId
import com.gatuno.testing.FakeCore

/** The first of the two users of [FakeBookActions]. */
val ANA = AuthState.SignedIn(UserId("123e4567-e89b-12d3-a456-426614174001"), emptyList())

/** The other user of [FakeBookActions]. */
val BRUNO = AuthState.SignedIn(UserId("123e4567-e89b-12d3-a456-426614174002"), emptyList())

/**
 * What the quick actions of a book card read and ask of a core (#611): set [user] and [connection], and
 * read [asked]. [install] puts it in the core of a test.
 */
class FakeBookActions(
    first: AuthState = ANA,
) {
    private val session = FakeScreenObject(first)
    private val app = FakeScreenObject(global(Connection.ONLINE))
    private val downloads = FakeScreenObject(Unit).also { it.answer(DOWNLOAD) { BookDownload.Queued } }

    var user: AuthState by session::state

    var connection: Connection
        get() = app.state.connection
        set(value) {
            app.state = global(value)
        }

    /** Every book that was asked to be downloaded, in order. */
    val asked: List<BookToDownload> get() = downloads.commands.map { it.arguments.single() as BookToDownload }

    /** How many subscriptions to the session and to the app are open. */
    val subscriptions: Int get() = session.subscriptionCount + app.subscriptionCount

    /** Makes [answer] what a download answers, or throws. */
    fun answer(answer: () -> BookDownload) = downloads.answer(DOWNLOAD, answer)

    /** Puts the session, the app and the downloads in [core]; a test that has an app of its own sets it after. */
    fun install(core: FakeCore) {
        core.session =
            object : FakeSession() {
                override fun subscribeAuthState(listener: AuthStateListener): Subscription =
                    session.subscribe(listener::value, listener::closed)
            }
        core.app =
            object : FakeApp() {
                override fun subscribeGlobalState(listener: GlobalStateListener): Subscription =
                    app.subscribe(listener::value, listener::closed)
            }
        core.downloads =
            object : FakeDownloads() {
                override suspend fun downloadBook(wanted: BookToDownload): BookDownload =
                    downloads.command(DOWNLOAD, wanted)
            }
    }

    private companion object {
        const val DOWNLOAD = "downloadBook"

        fun global(connection: Connection) = GlobalState(connection, null, Destination.DownloadRules)
    }
}
