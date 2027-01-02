package com.gatuno.features.bookdetails

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.AutomaticDownload
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsBook
import com.gatuno.core.ffi.BookDetailsBookType
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsChapterKind
import com.gatuno.core.ffi.BookDetailsContent
import com.gatuno.core.ffi.BookDetailsDownload
import com.gatuno.core.ffi.BookDetailsDownloadAll
import com.gatuno.core.ffi.BookDetailsDownloads
import com.gatuno.core.ffi.BookDetailsFailure
import com.gatuno.core.ffi.BookDetailsGroup
import com.gatuno.core.ffi.BookDetailsLabel
import com.gatuno.core.ffi.BookDetailsOpenable
import com.gatuno.core.ffi.BookDetailsOrder
import com.gatuno.core.ffi.BookDetailsPaging
import com.gatuno.core.ffi.BookDetailsPick
import com.gatuno.core.ffi.BookDetailsPrimary
import com.gatuno.core.ffi.BookDetailsReading
import com.gatuno.core.ffi.BookDetailsSource
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.BookDetailsTap
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.GlobalState
import com.gatuno.core.ffi.GlobalStateListener
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ids.BookId
import com.gatuno.core.ids.ChapterId
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.imagePathsOf
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.BookDetailsRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeApp
import com.gatuno.testing.fakes.FakeBookDetailsObject
import com.gatuno.testing.fakes.FakeBookDetailsScreen
import com.gatuno.testing.fakes.FakeScreenObject
import com.gatuno.testing.fakes.ScriptedImages
import com.gatuno.testing.stringRes
import kotlin.coroutines.EmptyCoroutineContext

internal val BOOK = BookId("00000000-0000-4000-8000-000000000001")

internal fun chapterId(number: Int) = ChapterId("00000000-0000-4000-9000-%012d".format(number))

internal fun chapter(
    number: Int,
    reading: BookDetailsReading = BookDetailsReading.UNREAD,
    openAt: Int = 0,
) = BookDetailsChapter(
    chapterId = chapterId(number),
    title = "Part $number",
    index = number.toDouble(),
    languageCode = "pt-BR",
    kind = BookDetailsChapterKind.IMAGE,
    openable = BookDetailsOpenable.READY,
    reading = reading,
    openAt = openAt.toUInt(),
    download = BookDetailsDownload.NotDownloaded,
    tap = BookDetailsTap.Ask(BookDetailsAction.DOWNLOAD),
    pick = BookDetailsPick.UNPICKED,
    group = BookDetailsGroup.Single,
)

internal val Book =
    BookDetailsBook(
        bookId = BOOK,
        title = "Red Blade",
        description = "A sword that cuts only what its bearer hates.",
        cover = "https://example.com/covers/1.png",
        authors = listOf(BookDetailsLabel("a1", "Kenji Sato"), BookDetailsLabel("a2", "Aya Mori")),
        tags = listOf(BookDetailsLabel("t1", "Action"), BookDetailsLabel("t2", "Samurai")),
        sensitiveContent = emptyList(),
        bookType = BookDetailsBookType.MANGA,
        publicationYear = 2021u,
        originalLanguage = null,
        chapterCount = 120u,
    )

/** [this] with a download in [state], and the tap the core gives it. */
internal fun BookDetailsChapter.with(
    state: BookDetailsDownload,
    size: ULong = 34_200_000uL,
) = copy(
    download = state,
    tap =
        when (state) {
            BookDetailsDownload.NotDownloaded -> BookDetailsTap.Ask(BookDetailsAction.DOWNLOAD)
            BookDetailsDownload.Paused -> BookDetailsTap.Ask(BookDetailsAction.RESUME)
            is BookDetailsDownload.Failed -> BookDetailsTap.FailedOptions(state.reason)
            BookDetailsDownload.Done -> BookDetailsTap.DoneOptions(size)
            else -> BookDetailsTap.Ask(BookDetailsAction.PAUSE)
        },
)

internal val NoDownloads =
    BookDetailsDownloads(
        strip = null,
        selection = null,
        downloadAll = BookDetailsDownloadAll.AVAILABLE,
        removal = null,
        automatic = AutomaticDownload.DISABLED,
        notice = null,
    )

/** The book of the server with [chapters], all of them. */
internal fun details(
    chapters: List<BookDetailsChapter> = (1..3).map { chapter(it) },
    paging: BookDetailsPaging = BookDetailsPaging.End,
    primary: BookDetailsPrimary = BookDetailsPrimary.Unavailable,
) = BookDetailsContent(
    book = Book,
    bookSource = BookDetailsSource.SERVER,
    order = BookDetailsOrder.DESCENDING,
    languages = emptyList(),
    language = null,
    readLanguage = null,
    chapters = chapters,
    chaptersSource = BookDetailsSource.SERVER,
    paging = paging,
    primary = primary,
    primaryNumber = null,
    read = null,
    downloads = NoDownloads,
)

internal fun loaded(content: BookDetailsContent = details()) = BookDetailsState.Loaded(content)

internal val SessionEnded = BookDetailsState.Failed(BookDetailsFailure.Shared(ErrorCode.SessionEnded()))

internal class RecordingNavigator : Navigator {
    val opened = mutableListOf<Destination>()
    var backs = 0

    override fun open(destination: Destination) {
        opened += destination
    }

    override fun signedIn(returnTo: ReturnTarget?) = error("the details report no sign-in")

    override fun back() {
        backs++
    }
}

internal class WatchedApp : FakeApp() {
    val script = FakeScreenObject(GlobalState(Connection.ONLINE, null, Destination.DownloadRules))

    override fun subscribeGlobalState(listener: GlobalStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)
}

/** The details of a book over the fake core, with everything a test drives or reads. */
internal class BookDetailsFixture(
    first: BookDetailsState = loaded(),
) {
    val books = FakeBookDetailsObject(first)
    val app = WatchedApp()
    val navigator = RecordingNavigator()
    val images = ScriptedImages()
    val core =
        FakeCore().also {
            it.bookDetails = books
            it.app = app
            it.images = images
        }
    val screen: FakeBookDetailsScreen get() = books.screens.last()
    var shown by mutableStateOf(true)

    var state: BookDetailsState
        get() = screen.script.state
        set(value) {
            screen.script.state = value
        }

    /** The names of the commands the object received, in order. */
    val commands: List<String> get() = screen.script.commands.map { it.name }

    fun connection(connection: Connection) {
        app.script.state = app.script.state.copy(connection = connection)
    }

    /** Shows the screen the entry answers for the book, in a back-stack entry of its own. */
    fun show(
        rule: ComposeContentTestRule,
        setContent: (@Composable () -> Unit) -> Unit = { rule.setContent(it) },
    ) {
        setContent { if (shown) Host() }
        rule.waitForIdle()
    }

    @Composable
    private fun Host() {
        val screen = checkNotNull(BookDetailsFeature().screen(Destination.BookDetails(BOOK)))
        GatunoTheme(ThemeChoice.Light, false) {
            ImagePathsProvider(imagePathsOf(core), EmptyCoroutineContext) {
                NavHost(rememberNavController(), startDestination = BookDetailsRoute(BOOK.value)) {
                    composable<BookDetailsRoute> { screen(ScreenContext(core, navigator = navigator)) }
                }
            }
        }
    }
}

/** A string resource with its arguments, as the screen formats it. */
internal fun text(
    id: Int,
    vararg arguments: Any,
): String = stringRes(id).format(*arguments)
