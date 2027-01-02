package com.gatuno.featureapi.route

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.navigation.toRoute
import com.gatuno.core.ffi.BrowseSort
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.LaunchFocus
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ids.BookId
import com.gatuno.core.ids.ChapterId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class DestinationCodecTest {
    @get:Rule
    val compose = createComposeRule()

    /** One row per variant of `Destination`, and a row per kind of return target and launch intent. */
    private val table: List<Pair<Destination, Route>> =
        listOf(
            Destination.Home to HomeRoute,
            Destination.Library to LibraryRoute,
            Destination.Browse(LaunchIntent(null, null)) to BrowseRoute(),
            Destination.Browse(LaunchIntent(LaunchFocus.SEARCH, BrowseSort.PUBLISHED_OLDEST)) to
                BrowseRoute(LaunchFocusRoute.SEARCH, BrowseSortRoute.PUBLISHED_OLDEST),
            Destination.BookDetails(BookId(ID)) to BookDetailsRoute(ID),
            Destination.Reader(ChapterId(ID), null) to ReaderRoute(ID),
            Destination.Reader(ChapterId(ID), 0u) to ReaderRoute(ID, 0),
            Destination.Reader(ChapterId(ID), UInt.MAX_VALUE) to ReaderRoute(ID, UInt.MAX_VALUE.toLong()),
            Destination.SettingsHub to SettingsHubRoute,
            Destination.Appearance to AppearanceRoute,
            Destination.Reading to ReadingRoute,
            Destination.DownloadRules to DownloadRulesRoute,
            Destination.AppLock to AppLockRoute,
            Destination.MfaSettings to MfaSettingsRoute,
            Destination.Profile to ProfileRoute,
            Destination.Certificates to CertificatesRoute,
            Destination.About to AboutRoute,
            Destination.RequestsList to RequestsListRoute,
            Destination.RequestForm to RequestFormRoute,
            Destination.Welcome to WelcomeRoute,
            Destination.Failure to FailureRoute,
        ) +
            returnTargets.flatMap { (target, kind, book) ->
                listOf(
                    Destination.SignIn(target) to SignInRoute(kind, book),
                    Destination.SignUp(target) to SignUpRoute(kind, book),
                    Destination.MfaChallenge(target) to MfaChallengeRoute(kind, book),
                )
            }

    @Test
    fun every_variant_has_a_row() {
        val variants =
            Destination::class.java.declaredClasses
                .filter { Destination::class.java.isAssignableFrom(it) }
                .toSet()
        assertEquals(variants, table.map { it.first.javaClass }.toSet())
    }

    @Test
    fun a_destination_round_trips_through_its_route() {
        table.forEach { (destination, route) ->
            assertEquals(route, DestinationCodec.toRoute(destination))
            assertEquals(destination, DestinationCodec.toDestination(route))
        }
    }

    @Test
    fun an_id_is_kept_lowercase() {
        val route = BookDetailsRoute(ID.uppercase())
        assertEquals(Destination.BookDetails(BookId(ID)), DestinationCodec.toDestination(route))
    }

    @Test
    fun a_route_with_content_that_does_not_convert_gives_no_destination() {
        val bad = "not-a-uuid"
        val routes =
            listOf(
                BookDetailsRoute(bad),
                ReaderRoute(bad),
                ReaderRoute(ID, -1),
                ReaderRoute(ID, UInt.MAX_VALUE.toLong() + 1),
                SignInRoute(ReturnKind.BOOK_DETAILS, bad),
                SignUpRoute(ReturnKind.BOOK_DETAILS, null),
                MfaChallengeRoute(ReturnKind.BOOK_DETAILS),
            )
        routes.forEach { assertNull(it.toString(), DestinationCodec.toDestination(it)) }
    }

    @Test
    fun a_route_that_does_not_convert_gives_no_destination() {
        val unknown = object : Route {}
        assertNull(DestinationCodec.toDestination(unknown))
    }

    @Test
    fun a_route_survives_navigation_compose_saved_state() {
        val restoration = StateRestorationTester(compose)
        var controller: NavHostController? = null
        val start = BrowseRoute(LaunchFocusRoute.SEARCH, BrowseSortRoute.TITLE_ASCENDING)
        restoration.setContent {
            val navController = rememberNavController().also { controller = it }
            Routes(navController)
        }
        val sentBack = SignInRoute(ReturnKind.BOOK_DETAILS, ID)
        compose.runOnUiThread { controller?.run { navigate(start).also { navigate(sentBack) } } }
        compose.waitForIdle()
        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()
        val entry = requireNotNull(controller?.currentBackStackEntry)
        assertEquals(sentBack, entry.toRoute<SignInRoute>())
        val previous = requireNotNull(controller?.previousBackStackEntry)
        assertEquals(start, previous.toRoute<BrowseRoute>())
        assertEquals(
            Destination.SignIn(ReturnTarget.BookDetails(BookId(ID))),
            DestinationCodec.toDestination(entry.toRoute<SignInRoute>()),
        )
    }

    @Composable
    private fun Routes(navController: NavHostController) {
        NavHost(navController = navController, startDestination = HomeRoute) {
            composable<HomeRoute> { Text(text = "home") }
            composable<BrowseRoute> { Text(text = "browse") }
            composable<SignInRoute> { Text(text = "sign in") }
        }
    }

    private companion object {
        const val ID = "123e4567-e89b-12d3-a456-426614174000"

        /** Each kind of return target, and none: the target, then its flat fields. */
        val returnTargets: List<Triple<ReturnTarget?, ReturnKind?, String?>> =
            listOf(
                Triple(null, null, null),
                Triple(ReturnTarget.RequestsList, ReturnKind.REQUESTS_LIST, null),
                Triple(ReturnTarget.RequestForm, ReturnKind.REQUEST_FORM, null),
                Triple(ReturnTarget.BookDetails(BookId(ID)), ReturnKind.BOOK_DETAILS, ID),
                Triple(ReturnTarget.Profile, ReturnKind.PROFILE, null),
                Triple(ReturnTarget.MfaSettings, ReturnKind.MFA_SETTINGS, null),
            )
    }
}
