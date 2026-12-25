package com.gatuno.designsystem.book

import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.AuthStateListener
import com.gatuno.core.ffi.BookDownload
import com.gatuno.core.ffi.BookToDownload
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.components.molecules.book.BookKind
import com.gatuno.designsystem.components.molecules.book.BookSummary
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.ANA
import com.gatuno.testing.fakes.BRUNO
import com.gatuno.testing.fakes.FakeBookActions
import com.gatuno.testing.fakes.FakeSession
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper
import kotlin.concurrent.thread

internal val Pressed =
    PressedBook(
        BookId("00000000-0000-4000-8000-000000000001"),
        BookSummary("Blue Period", BookKind.Manga, null),
    )

/** The quick actions of the cards of a screen, over the session, the app and the downloads of a fake core. */
@RunWith(RobolectricTestRunner::class)
class BookActionsTest {
    private val fake = FakeBookActions()
    private val core = FakeCore().also(fake::install)
    private val scope = CoroutineScope(Dispatchers.Main.immediate)
    private val actions = BookActions(core, scope)

    @After
    fun end() = scope.cancel()

    private fun settle() = ShadowLooper.idleMainLooper()

    private fun pressed() {
        actions.show(Pressed)
        settle()
    }

    private fun downloadThat(answer: () -> BookDownload): BookActionsNotice? {
        fake.answer(answer)
        pressed()
        actions.download()
        settle()
        return actions.notice.value
    }

    @Test
    fun `a pressed book opens for the user who is there, and nothing is watched before`() {
        assertEquals(0, fake.subscriptions)
        pressed()
        assertEquals(OpenBookActions(Pressed, ANA.userId, Connection.ONLINE), actions.open.value)
    }

    @Test
    fun `the open sheet follows the connection`() {
        pressed()
        fake.connection = Connection.OFFLINE
        settle()
        assertEquals(Connection.OFFLINE, actions.open.value?.connection)
    }

    @Test
    fun `a sign-out closes it and it stays closed when the user is back`() {
        pressed()
        fake.user = AuthState.SignedOut
        settle()
        assertNull(actions.open.value)
        assertEquals(0, fake.subscriptions)
        fake.user = ANA
        settle()
        assertNull(actions.open.value)
    }

    @Test
    fun `another user closes it, also one who signs in over a guest`() {
        pressed()
        fake.user = BRUNO
        settle()
        assertNull(actions.open.value)

        fake.user = AuthState.SignedOut
        pressed()
        assertNotNull(actions.open.value)
        fake.user = BRUNO
        settle()
        assertNull(actions.open.value)
    }

    @Test
    fun `a new role of the same user leaves it open`() {
        pressed()
        fake.user = ANA.copy(roles = listOf("admin"))
        settle()
        assertNotNull(actions.open.value)
    }

    @Test
    fun `a download says who asked, closes the sheet and is asked once`() {
        pressed()
        actions.download()
        // Before the looper runs again: the core has it when the call returns.
        assertEquals(listOf(BookToDownload(Pressed.id, ANA.userId)), fake.asked)
        actions.download()
        settle()
        assertEquals(1, fake.asked.size)
        assertNull(actions.open.value)
        assertNull(actions.notice.value)
        assertEquals(0, fake.subscriptions)
    }

    @Test
    fun `the download of a sheet names its user though the session changed before the sheet heard`() {
        pressed()
        // As the core tells it: on a thread of its own, so the main thread has it later.
        thread { fake.user = BRUNO }.join()
        actions.download()
        assertEquals(listOf(ANA.userId), fake.asked.map { it.askedBy })
    }

    @Test
    fun `a guest downloads as the guest`() {
        fake.user = AuthState.SignedOut
        pressed()
        actions.download()
        assertEquals(listOf(null), fake.asked.map { it.askedBy })
    }

    @Test
    fun `the book is taken once`() {
        pressed()
        assertEquals(Pressed, actions.take())
        assertNull(actions.take())
        assertNull(actions.open.value)
    }

    @Test
    fun `what a download could not do is told until it was shown`() {
        assertEquals(BookActionsNotice.NeedsServer, downloadThat { throw ErrorCode.Offline() })
        actions.noticeTold()
        assertNull(actions.notice.value)
        assertEquals(BookActionsNotice.Incomplete, downloadThat { throw ErrorCode.ServerException() })
        assertEquals(BookActionsNotice.Incomplete, downloadThat { BookDownload.Incomplete(2u) })
        assertEquals(BookActionsNotice.CutShort(200u, 250u), downloadThat { BookDownload.CutShort(200u, 250u) })
    }

    @Test
    fun `a notice that waits goes away with the user who asked, and is not back with them`() {
        assertEquals(BookActionsNotice.NeedsServer, downloadThat { throw ErrorCode.Offline() })
        fake.user = BRUNO
        settle()
        assertNull(actions.notice.value)
        assertEquals(0, fake.subscriptions)
        fake.user = ANA
        settle()
        assertNull(actions.notice.value)
    }

    @Test
    fun `the notice of a user who left before the answer is never told`() {
        fake.answer {
            fake.user = BRUNO
            throw ErrorCode.Offline()
        }
        pressed()
        actions.download()
        settle()
        assertNull(actions.notice.value)
        assertEquals(0, fake.subscriptions)
    }

    @Test
    fun `nothing is watched once a notice was shown`() {
        downloadThat { throw ErrorCode.Offline() }
        assertEquals(1, fake.subscriptions)
        actions.noticeTold()
        settle()
        assertEquals(0, fake.subscriptions)
    }

    @Test
    fun `the end of a session is not told to whoever is there now`() {
        assertNull(downloadThat { BookDownload.SessionChanged })
        assertNull(downloadThat { BookDownload.Stopped })
        assertNull(downloadThat { throw ErrorCode.SessionEnded() })
        assertNull(downloadThat { throw ErrorCode.ChangingServer() })
    }

    @Test
    fun `a core that refuses the session opens nothing`() {
        core.session =
            object : FakeSession() {
                override fun subscribeAuthState(listener: AuthStateListener): Subscription =
                    throw ErrorCode.ChangingServer()
            }
        pressed()
        assertNull(actions.open.value)
    }
}
