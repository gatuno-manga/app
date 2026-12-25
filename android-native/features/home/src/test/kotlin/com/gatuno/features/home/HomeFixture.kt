package com.gatuno.features.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCompositionContext
import androidx.compose.runtime.setValue
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.GlobalState
import com.gatuno.core.ffi.GlobalStateListener
import com.gatuno.core.ffi.HomeBook
import com.gatuno.core.ffi.HomeBookType
import com.gatuno.core.ffi.HomeRetry
import com.gatuno.core.ffi.HomeSection
import com.gatuno.core.ffi.HomeSectionError
import com.gatuno.core.ffi.HomeSort
import com.gatuno.core.ffi.HomeSortDirection
import com.gatuno.core.ffi.HomeSortField
import com.gatuno.core.ffi.HomeState
import com.gatuno.core.ffi.HomeStatus
import com.gatuno.core.ffi.HomeVisibility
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
import com.gatuno.featureapi.TabReselected
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeAccount
import com.gatuno.testing.fakes.FakeApp
import com.gatuno.testing.fakes.FakeBookActions
import com.gatuno.testing.fakes.FakeHomeObject
import com.gatuno.testing.fakes.FakeHomeScreen
import com.gatuno.testing.fakes.FakeScreenObject
import com.gatuno.testing.fakes.ScriptedImages
import com.gatuno.testing.stringRes
import kotlinx.coroutines.Job
import kotlinx.coroutines.job
import kotlin.coroutines.EmptyCoroutineContext

internal val UPDATED = HomeSort(HomeSortField.UPDATED_AT, HomeSortDirection.DESCENDING)
internal val ADDED = HomeSort(HomeSortField.CREATED_AT, HomeSortDirection.DESCENDING)

internal fun bookId(number: Int) = BookId("00000000-0000-4000-8000-%012d".format(number))

internal fun book(
    number: Int,
    title: String = "Book $number",
) = HomeBook(
    bookId = bookId(number),
    title = title,
    description = "About $title",
    cover = "https://example.com/covers/$number.png",
    bookType = HomeBookType.MANGA,
    totalChapters = 3u,
)

internal fun shown(
    vararg books: HomeBook,
    sort: HomeSort? = null,
    error: HomeSectionError? = null,
) = HomeSection(HomeVisibility.SHOWN, books.toList(), error, HomeRetry.IDLE, sort)

internal fun hidden() = HomeSection(HomeVisibility.HIDDEN, emptyList(), null, HomeRetry.IDLE, null)

internal fun loading(sort: HomeSort? = null) =
    HomeSection(HomeVisibility.LOADING, emptyList(), null, HomeRetry.IDLE, sort)

/** A home with books in every section: 1 to 3 featured, 11 and 12 continued, 21 updated, 31 added. */
internal fun ready() =
    HomeState(
        featured = shown(book(1), book(2), book(3)),
        latestUpdates = shown(book(21), sort = UPDATED),
        recentlyAdded = shown(book(31), sort = ADDED),
        continueReading = shown(book(11), book(12)),
        status = HomeStatus.Ready,
    )

/** A home with nothing in any section, which says [status]. */
internal fun nothing(status: HomeStatus) = HomeState(hidden(), hidden(), hidden(), hidden(), status)

/** An account whose summary the test drives. */
internal class WatchedAccount(
    first: ProfileSummary,
) : FakeAccount() {
    val script = FakeScreenObject(first)

    override fun subscribeProfileSummary(listener: ProfileSummaryListener): Subscription =
        script.subscribe(listener::value, listener::closed)
}

/** An app crate whose connection the test drives. */
internal class WatchedApp(
    first: Connection,
) : FakeApp() {
    val script = FakeScreenObject(global(first))

    override fun subscribeGlobalState(listener: GlobalStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)
}

internal fun global(connection: Connection) = GlobalState(connection, null, Destination.DownloadRules)

internal class RecordingNavigator : Navigator {
    val opened = mutableListOf<Destination>()

    override fun open(destination: Destination) {
        opened += destination
    }

    override fun signedIn(returnTo: ReturnTarget?) = error("the home reports no sign-in")

    override fun back() = error("the home does not go back")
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

/** The home over the fake core, with everything a test drives or reads. */
internal class HomeFixture(
    first: HomeState = ready(),
    profile: ProfileSummary = ProfileSummary.SignedIn("Ana", null),
    connection: Connection = Connection.ONLINE,
) {
    val home = FakeHomeObject(first)
    val account = WatchedAccount(profile)
    val app = WatchedApp(connection)
    val bookActions = FakeBookActions()
    val images = ScriptedImages()
    val navigator = RecordingNavigator()
    val lifecycle = DrivenLifecycle()
    var reselected by mutableStateOf(TabReselected.None)

    /** The focus of the window, which a test moves as a keyboard does. */
    lateinit var focus: FocusManager
        private set

    /** Every effect of the composition; ending it from another thread frees a main thread that spins in one. */
    lateinit var effects: Job
        private set
    val screen: FakeHomeScreen get() = home.screens.single()

    val core =
        FakeCore().also {
            bookActions.install(it)
            it.home = home
            it.account = account
            it.app = app
            it.images = images
        }

    /** Shows the screen the entry answers for the home, in a back-stack entry of its own. */
    fun show(
        rule: ComposeContentTestRule,
        setContent: (@Composable () -> Unit) -> Unit = { rule.setContent(it) },
    ) {
        val screen = checkNotNull(HomeFeature().screen(Destination.Home))
        setContent {
            effects = rememberCompositionContext().effectCoroutineContext.job
            GatunoTheme(ThemeChoice.Light, false) {
                focus = LocalFocusManager.current
                ImagePathsProvider(imagePathsOf(core), EmptyCoroutineContext) {
                    NavHost(rememberNavController(), startDestination = HomeRoute) {
                        composable<HomeRoute> {
                            CompositionLocalProvider(LocalLifecycleOwner provides lifecycle) {
                                screen(ScreenContext(core, reselected, navigator))
                            }
                        }
                    }
                }
            }
        }
        rule.waitForIdle()
    }
}

/** A string resource with its arguments, as the screen formats it. */
internal fun text(
    id: Int,
    vararg arguments: Any,
): String = stringRes(id).format(*arguments)

private val isButton = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)

/** The button with [name], which is its text or its description. */
internal fun button(name: String): SemanticsMatcher = isButton and (hasText(name) or hasContentDescription(name))
