package com.gatuno.app.shell

import androidx.compose.runtime.Composable
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.toRoute
import com.gatuno.designsystem.book.CoverTransitionPage
import com.gatuno.featureapi.route.AboutRoute
import com.gatuno.featureapi.route.AppLockRoute
import com.gatuno.featureapi.route.AppearanceRoute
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
import com.gatuno.featureapi.route.ReadingRoute
import com.gatuno.featureapi.route.RequestFormRoute
import com.gatuno.featureapi.route.RequestsListRoute
import com.gatuno.featureapi.route.Route
import com.gatuno.featureapi.route.SettingsHubRoute
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.route.SignUpRoute
import com.gatuno.featureapi.route.WelcomeRoute
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.serializer

/**
 * What a navigation graph draws for an entry: the entry and the route it was opened with, which is
 * `null` when the saved arguments of the entry do not decode (case (e)).
 */
internal typealias EntryContent = @Composable (NavBackStackEntry, Route?) -> Unit

/**
 * One route type of #585, known to the graph. Navigation-compose reads an entry's route only
 * through a reified type, so this list is the one place that names them all; it declares no route
 * type and no codec, it only reads the ones of `:feature-api`.
 */
internal class RouteKind(
    val matches: (NavBackStackEntry) -> Boolean,
    val register: (NavGraphBuilder, EntryContent) -> Unit,
    val codec: RouteCodec,
)

/**
 * How a route of one type is read: from the entry that shows it ([read]), or as the string the saved
 * state of another entry holds ([write] and [parse]). Each answers `null` for a route or a string
 * of another type, and for what no longer decodes.
 */
internal class RouteCodec(
    val read: (NavBackStackEntry) -> Route?,
    val write: (Route) -> String?,
    val parse: (String) -> Route?,
)

private inline fun <reified T : Route> kind(): RouteKind =
    RouteKind(
        matches = { entry -> entry.destination.hasRoute<T>() },
        register = {
            graph,
            content,
            ->
            graph.composable<T> { entry ->
                CoverTransitionPage(entry.id, this) { content(entry, decoded { entry.toRoute<T>() }) }
            }
        },
        codec = codec<T>(serializer<T>()),
    )

private inline fun <reified T : Route> codec(serializer: KSerializer<T>): RouteCodec {
    val prefix = serializer.descriptor.serialName + " "
    return RouteCodec(
        // The inputs now: the saved state of the entry, where `replaceInputs` writes them (#587).
        read = { entry -> decoded { entry.savedStateHandle.toRoute<T>() } },
        write = { route -> (route as? T)?.let { prefix + Json.encodeToString(serializer, it) } },
        parse = { text ->
            if (text.startsWith(prefix)) {
                decoded { Json.decodeFromString(serializer, text.removePrefix(prefix)) }
            } else {
                null
            }
        },
    )
}

/** Arguments that no longer decode (a value saved by an older version) answer `null`, not a crash. */
@Suppress("TooGenericExceptionCaught") // the failure type depends on the codec; any of them means "drop"
private inline fun <T : Route> decoded(read: () -> T): T? =
    try {
        read()
    } catch (_: Exception) {
        null
    }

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
        kind<AppearanceRoute>(),
        kind<ReadingRoute>(),
        kind<DownloadRulesRoute>(),
        kind<AppLockRoute>(),
        kind<MfaSettingsRoute>(),
        kind<ProfileRoute>(),
        kind<CertificatesRoute>(),
        kind<AboutRoute>(),
        kind<RequestsListRoute>(),
        kind<RequestFormRoute>(),
        kind<WelcomeRoute>(),
        kind<FailureRoute>(),
    )

/** Registers a composable for every route type of [RouteKinds]. */
internal fun NavGraphBuilder.screens(content: EntryContent) {
    RouteKinds.forEach { it.register(this, content) }
}

/**
 * The page [entry] shows now: its inputs, read from its saved state, or `null` for an entry of a
 * graph or whose saved arguments do not decode. `NavBackStackEntry.toRoute` keeps the route the
 * entry was opened with, so it is not used here. A settings entry with a sub-page chosen in its list
 * is that sub-page for the rules of the stack (`SET-R7`).
 */
internal fun routeOf(entry: NavBackStackEntry): Route? {
    val route =
        RouteKinds
            .firstOrNull { it.matches(entry) }
            ?.codec
            ?.read
            ?.invoke(entry)
    return if (route == SettingsHubRoute) chosenPage(entry) ?: route else route
}

/** [route] as a string the saved state of an entry can hold; [routeFrom] reads it back. */
internal fun textOf(route: Route): String = RouteKinds.firstNotNullOf { it.codec.write(route) }

/** The route [textOf] wrote, or `null` for a text that no longer decodes. */
internal fun routeFrom(text: String): Route? = RouteKinds.firstNotNullOfOrNull { it.codec.parse(text) }
