package com.gatuno.app.shell

import androidx.compose.runtime.Composable
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.toRoute
import com.gatuno.featureapi.route.AppLockRoute
import com.gatuno.featureapi.route.BookDetailsRoute
import com.gatuno.featureapi.route.BrowseRoute
import com.gatuno.featureapi.route.CertificatesRoute
import com.gatuno.featureapi.route.DownloadRulesRoute
import com.gatuno.featureapi.route.FailureRoute
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.route.LibraryRoute
import com.gatuno.featureapi.route.MfaChallengeRoute
import com.gatuno.featureapi.route.MfaSettingsRoute
import com.gatuno.featureapi.route.ProfileRoute
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.featureapi.route.RequestFormRoute
import com.gatuno.featureapi.route.RequestsListRoute
import com.gatuno.featureapi.route.Route
import com.gatuno.featureapi.route.SettingsHubRoute
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.route.SignUpRoute
import com.gatuno.featureapi.route.WelcomeRoute

/** What a navigation graph draws for an entry: the entry and the route it was opened with. */
internal typealias EntryContent = @Composable (NavBackStackEntry, Route) -> Unit

/**
 * One route type of #585, known to the graph. Navigation-compose reads an entry's route only
 * through a reified type, so this list is the one place that names them all; it declares no route
 * type and no codec, it only reads the ones of `:feature-api`.
 */
internal class RouteKind(
    val read: (NavBackStackEntry) -> Route?,
    val register: (NavGraphBuilder, EntryContent) -> Unit,
)

private inline fun <reified T : Route> kind(): RouteKind =
    RouteKind(
        read = { entry -> if (entry.destination.hasRoute<T>()) entry.toRoute<T>() else null },
        register = { graph, content -> graph.composable<T> { entry -> content(entry, entry.toRoute<T>()) } },
    )

/** Every variant of the `Destination`, one route type each. */
internal val RouteKinds: List<RouteKind> =
    listOf(
        kind<HomeRoute>(),
        kind<LibraryRoute>(),
        kind<BrowseRoute>(),
        kind<BookDetailsRoute>(),
        kind<ReaderRoute>(),
        kind<SignInRoute>(),
        kind<SignUpRoute>(),
        kind<MfaChallengeRoute>(),
        kind<SettingsHubRoute>(),
        kind<DownloadRulesRoute>(),
        kind<AppLockRoute>(),
        kind<MfaSettingsRoute>(),
        kind<ProfileRoute>(),
        kind<CertificatesRoute>(),
        kind<RequestsListRoute>(),
        kind<RequestFormRoute>(),
        kind<WelcomeRoute>(),
        kind<FailureRoute>(),
    )

/** Registers a composable for every route type of [RouteKinds]. */
internal fun NavGraphBuilder.screens(content: EntryContent) {
    RouteKinds.forEach { it.register(this, content) }
}

/** The route [entry] was opened with, or `null` for an entry of a graph. */
internal fun routeOf(entry: NavBackStackEntry): Route? = RouteKinds.firstNotNullOfOrNull { it.read(entry) }
