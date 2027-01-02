package com.gatuno.features.bookrequests

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.BookRequestField
import com.gatuno.core.ffi.BookRequestFieldState
import com.gatuno.core.ffi.BookRequestFormStage
import com.gatuno.core.ffi.BookRequestFormState
import com.gatuno.core.ffi.BookRequestItem
import com.gatuno.core.ffi.BookRequestListState
import com.gatuno.core.ffi.BookRequestLoad
import com.gatuno.core.ffi.BookRequestMore
import com.gatuno.core.ffi.BookRequestSource
import com.gatuno.core.ffi.BookRequestStatus
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ids.LinkTarget
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.Relaunch
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.RequestFormRoute
import com.gatuno.featureapi.route.RequestsListRoute
import com.gatuno.featureapi.route.Route
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.EmptyBookRequestForm
import com.gatuno.testing.fakes.FakeBookRequestFormScreen
import com.gatuno.testing.fakes.FakeBookRequestListScreen
import com.gatuno.testing.fakes.FakeBookRequestsObject
import com.gatuno.testing.fakes.FakeScreenObject
import com.gatuno.testing.stringRes

internal const val TITLE = "Solo Leveling"
internal const val ADDRESS = "https://example.com/solo-leveling"

/** Noon of 12 November 2026 in UTC: the same day in most zones. */
private const val NOVEMBER_12 = 1_794_484_800_000

internal fun request(number: Int) =
    BookRequestItem(
        requestId = "r$number",
        title = "Book $number",
        url = "https://example.com/books/$number",
        link = LinkTarget("https://example.com/books/$number"),
        reason = null,
        status = BookRequestStatus.PENDING,
        rejectionMessage = null,
        createdAtMillis = NOVEMBER_12,
    )

internal val rejected =
    request(0).copy(
        title = TITLE,
        url = ADDRESS,
        link = LinkTarget(ADDRESS),
        reason = "To read it all",
        status = BookRequestStatus.REJECTED,
        rejectionMessage = "Already in the library",
    )

internal val Exhausted = BookRequestLoad.Ready(BookRequestMore.EXHAUSTED)
internal val Available = BookRequestLoad.Ready(BookRequestMore.AVAILABLE)

internal fun listOfRequests(
    vararg requests: BookRequestItem,
    load: BookRequestLoad = Exhausted,
) = BookRequestListState(requests.toList(), BookRequestSource.SERVER, load)

internal fun manyRequests(
    count: Int,
    load: BookRequestLoad = Exhausted,
) = listOfRequests(*Array(count) { request(it + 1) }, load = load)

/** A form the core would send. */
internal val ReadyForm =
    EmptyBookRequestForm.copy(
        title = TITLE,
        url = ADDRESS,
        titleState = BookRequestFieldState.VALID,
        urlState = BookRequestFieldState.VALID,
        stage = BookRequestFormStage.READY,
    )

/** Holds the ViewModels as an Activity does: a new one is what process death leaves. */
internal class Owner : ViewModelStoreOwner {
    override val viewModelStore = ViewModelStore()
}

/** The two screens over the fake core, in a host that pushes and pops them as the shell does. */
internal class RequestsFixture(
    list: BookRequestListState = listOfRequests(rejected),
    form: BookRequestFormState = EmptyBookRequestForm,
) {
    val requests = FakeBookRequestsObject(list, form)
    val core = FakeCore().also { it.bookRequests = requests }
    val opened = mutableListOf<Destination>()
    val relaunches = mutableListOf<Relaunch>()
    var backs = 0
    val feature = BookRequestsFeature()
    lateinit var controller: NavHostController

    /** Read when the host is composed for the first time. */
    var owner = Owner()

    val list: FakeBookRequestListScreen get() = requests.lists.last()
    val form: FakeBookRequestFormScreen get() = requests.forms.last()

    private val navigator =
        object : Navigator {
            override fun open(destination: Destination) {
                opened += destination
                if (destination == Destination.RequestForm) controller.navigate(RequestFormRoute)
            }

            override fun signedIn(returnTo: ReturnTarget?) = error("the requests report no sign-in")

            override fun back() {
                backs++
                controller.popBackStack()
            }
        }

    fun show(
        rule: ComposeContentTestRule,
        start: Route = RequestsListRoute,
    ) {
        rule.setContent { Content(start) }
        rule.waitForIdle()
    }

    @Composable
    fun Content(start: Route) {
        CompositionLocalProvider(LocalViewModelStoreOwner provides remember { owner }) { Host(start) }
    }

    @Composable
    private fun Host(start: Route) {
        controller = rememberNavController()
        GatunoTheme(ThemeChoice.Dark, false) {
            NavHost(controller, startDestination = start) {
                composable<RequestsListRoute> { Screen(Destination.RequestsList) }
                composable<RequestFormRoute> { Screen(Destination.RequestForm) }
            }
        }
    }

    @Composable
    private fun Screen(destination: Destination) {
        val context = ScreenContext(core, navigator = navigator, relaunch = { relaunches += it })
        checkNotNull(feature.screen(destination))(context)
    }
}

/** The names of the commands the object received, in order. */
internal val FakeScreenObject<*>.names: List<String> get() = commands.map { it.name }

/** What the form was last told that [field] holds. */
internal fun FakeBookRequestFormScreen.typed(field: BookRequestField): Any? =
    script.commands
        .last { it.name == "setField" && it.arguments.first() == field }
        .arguments
        .last()

internal fun text(
    id: Int,
    vararg arguments: Any,
): String = stringRes(id).format(*arguments)
