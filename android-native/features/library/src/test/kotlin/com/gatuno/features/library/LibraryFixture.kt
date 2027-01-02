package com.gatuno.features.library

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.DownloadsAttention
import com.gatuno.core.ffi.DownloadsBook
import com.gatuno.core.ffi.DownloadsContent
import com.gatuno.core.ffi.DownloadsNow
import com.gatuno.core.ffi.DownloadsOffers
import com.gatuno.core.ffi.DownloadsPageState
import com.gatuno.core.ffi.DownloadsPhase
import com.gatuno.core.ffi.DownloadsPortion
import com.gatuno.core.ffi.DownloadsRemoval
import com.gatuno.core.ffi.DownloadsRoom
import com.gatuno.core.ffi.DownloadsSpace
import com.gatuno.core.ffi.DownloadsStanding
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.core.ffi.ProfileSummaryListener
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.imagePathsOf
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.LibraryRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeAccount
import com.gatuno.testing.fakes.FakeDownloadsPage
import com.gatuno.testing.fakes.FakeLibraryObject
import com.gatuno.testing.fakes.FakeScreenObject
import com.gatuno.testing.fakes.ScriptedImages
import kotlin.coroutines.EmptyCoroutineContext

internal val NO_OFFERS = DownloadsOffers(pause = 0u, resume = 0u, retry = 0u)

/** The marks of two users. */
internal const val ANA = 11uL
internal const val BIA = 22uL
private const val MB = 1_000_000uL

internal fun bookId(number: Int) = BookId("00000000-0000-4000-8000-%012d".format(number))

/** Book [number], with 7 of 10 chapters in 100 MB and nothing to say. */
internal fun book(
    number: Int,
    standing: DownloadsStanding = DownloadsStanding.Settled,
    offers: DownloadsOffers = NO_OFFERS,
) = DownloadsBook(
    bookId = bookId(number),
    title = "Book $number",
    cover = null,
    done = 7u,
    total = 10u,
    bytes = 100uL * MB,
    standing = standing,
    offers = offers,
    removal = DownloadsRemoval(books = 1u, chapters = 8u, bytes = 100uL * MB),
)

internal fun running(finished: Int) =
    DownloadsNow(DownloadsPhase.DOWNLOADING, chapters = 3u, behind = 11u, books = 2u, finished.toUInt(), planned = 80u)

internal val ATTENTION = DownloadsAttention(chapters = 2u, books = 2u, title = null, reason = null)

/** A page of [books] that take 100 MB each, with 5 GB free. */
internal fun content(
    vararg books: DownloadsBook,
    now: DownloadsNow? = null,
    attention: DownloadsAttention? = null,
): DownloadsContent {
    val bytes = books.sumOf { it.bytes }
    return DownloadsContent(
        viewer = ANA,
        space =
            DownloadsSpace(
                usedBytes = bytes,
                freeBytes = 5_000uL * MB,
                room = DownloadsRoom.ENOUGH,
                largest = books.take(1).map { DownloadsPortion(it.title, it.bytes) },
                others = null,
            ),
        now = now,
        attention = attention,
        books = books.toList(),
        removal = DownloadsRemoval(books.size.toUInt(), books.sumOf { it.removal.chapters }, bytes),
        notice = null,
    )
}

internal fun loaded(content: DownloadsContent) = DownloadsPageState.Loaded(content)

/** An account whose summary the test drives. */
internal class WatchedAccount(
    first: ProfileSummary,
) : FakeAccount() {
    val script = FakeScreenObject(first)

    override fun subscribeProfileSummary(listener: ProfileSummaryListener): Subscription =
        script.subscribe(listener::value, listener::closed)
}

internal class RecordingNavigator : Navigator {
    val opened = mutableListOf<Destination>()

    override fun open(destination: Destination) {
        opened += destination
    }

    override fun signedIn(returnTo: ReturnTarget?) = error("the library reports no sign-in")

    override fun back() = error("the library does not go back")
}

/** A lifecycle the test moves, as the shell does when it hides a tab. */
internal class DrivenLifecycle : LifecycleOwner {
    private val registry = LifecycleRegistry.createUnsafe(this)
    override val lifecycle: Lifecycle get() = registry

    init {
        registry.currentState = Lifecycle.State.RESUMED
    }

    fun move(state: Lifecycle.State) {
        registry.currentState = state
    }
}

/**
 * The library tab over the fake core. Only the downloads, the account and the images are scripted: a
 * call of any other object of the core fails the test.
 */
internal class LibraryFixture(
    first: DownloadsPageState,
    profile: ProfileSummary = ProfileSummary.Guest,
) {
    val page = FakeDownloadsPage(first)
    val account = WatchedAccount(profile)
    val navigator = RecordingNavigator()
    val lifecycle = DrivenLifecycle()
    var state: DownloadsPageState by page.script::state

    val core =
        FakeCore().also {
            it.library = FakeLibraryObject(page)
            it.account = account
            it.images = ScriptedImages()
        }

    /** What was asked of the downloads, but what every page asks for as it opens. */
    fun asked(): List<List<Any?>> =
        page.script.commands
            .filter { it.name.startsWith("actOn") }
            .map { it.arguments }

    fun count(command: String): Int = page.script.commands.count { it.name == command }

    /** Shows the screen the entry answers for the library, in a back-stack entry of its own. */
    fun show(
        rule: ComposeContentTestRule,
        setContent: (@Composable () -> Unit) -> Unit = { rule.setContent(it) },
    ) {
        val screen = checkNotNull(LibraryFeature().screen(Destination.Library))
        setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                ImagePathsProvider(imagePathsOf(core), EmptyCoroutineContext) {
                    NavHost(rememberNavController(), startDestination = LibraryRoute) {
                        composable<LibraryRoute> {
                            CompositionLocalProvider(LocalLifecycleOwner provides lifecycle) {
                                screen(ScreenContext(core, navigator = navigator))
                            }
                        }
                    }
                }
            }
        }
        rule.waitForIdle()
    }
}
