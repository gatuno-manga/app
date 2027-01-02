package com.gatuno.featureapi.route

import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ids.BookId
import com.gatuno.core.ids.ChapterId

/**
 * The two-way codec between a [Route] and the UniFFI [Destination].
 *
 * Route fields are flat: a primitive, a string or an enum, which navigation-compose saves and
 * restores with no custom `NavType`. A nested closed type, such as a return target or the launch
 * intent of browse, is flattened into such fields in the route that carries it, and no route type
 * has a field of another route type. An id travels as a string and is checked by its newtype on
 * the way back. So no file declares a `NavType` or passes a `typeMap`.
 *
 * [toRoute] is a `when` with no `else`, so a variant without a route fails the build.
 * [toDestination] answers `null`, never an exception, for a route whose content does not
 * convert (an id that fails its newtype check, a page out of range, a value saved by an older
 * version): case (e) of the navigation contract, where the host drops the entry.
 */
object DestinationCodec {
    @Suppress("CyclomaticComplexMethod") // one case per variant: the table is the point
    fun toRoute(destination: Destination): Route =
        when (destination) {
            Destination.Home -> HomeRoute
            Destination.Library -> LibraryRoute
            is Destination.Browse -> FlatFields.browseRoute(destination.launch)
            is Destination.BookDetails -> BookDetailsRoute(destination.bookId.value)
            is Destination.Reader -> ReaderRoute(destination.chapterId.value, destination.page?.toLong())
            is Destination.SignIn -> signInRoute(destination.returnTo)
            is Destination.SignUp -> signUpRoute(destination.returnTo)
            is Destination.MfaChallenge -> mfaChallengeRoute(destination.returnTo)
            Destination.SettingsHub -> SettingsHubRoute
            Destination.Appearance -> AppearanceRoute
            Destination.Reading -> ReadingRoute
            Destination.DownloadRules -> DownloadRulesRoute
            Destination.AppLock -> AppLockRoute
            Destination.MfaSettings -> MfaSettingsRoute
            Destination.Profile -> ProfileRoute
            Destination.Certificates -> CertificatesRoute
            Destination.About -> AboutRoute
            Destination.RequestsList -> RequestsListRoute
            Destination.RequestForm -> RequestFormRoute
            Destination.Welcome -> WelcomeRoute
            Destination.Failure -> FailureRoute
        }

    @Suppress("CyclomaticComplexMethod", "LongMethod") // one case per variant: the table is the point
    fun toDestination(route: Route): Destination? =
        when (route) {
            HomeRoute -> Destination.Home
            LibraryRoute -> Destination.Library
            is BrowseRoute -> Destination.Browse(FlatFields.launchIntent(route))
            is BookDetailsRoute -> FlatFields.uuid(route.bookId)?.let { Destination.BookDetails(BookId(it)) }
            is ReaderRoute -> reader(route)
            is SignInRoute ->
                FlatFields
                    .returnTarget(
                        route.returnKind,
                        route.returnBookId,
                    )?.let { Destination.SignIn(it.value) }
            is SignUpRoute ->
                FlatFields
                    .returnTarget(
                        route.returnKind,
                        route.returnBookId,
                    )?.let { Destination.SignUp(it.value) }
            is MfaChallengeRoute ->
                FlatFields
                    .returnTarget(
                        route.returnKind,
                        route.returnBookId,
                    )?.let { Destination.MfaChallenge(it.value) }
            SettingsHubRoute -> Destination.SettingsHub
            AppearanceRoute -> Destination.Appearance
            ReadingRoute -> Destination.Reading
            DownloadRulesRoute -> Destination.DownloadRules
            AppLockRoute -> Destination.AppLock
            MfaSettingsRoute -> Destination.MfaSettings
            ProfileRoute -> Destination.Profile
            CertificatesRoute -> Destination.Certificates
            AboutRoute -> Destination.About
            RequestsListRoute -> Destination.RequestsList
            RequestFormRoute -> Destination.RequestForm
            WelcomeRoute -> Destination.Welcome
            FailureRoute -> Destination.Failure
            else -> null
        }

    private fun reader(route: ReaderRoute): Destination? {
        val chapter = FlatFields.uuid(route.chapterId)
        val inRange = route.page == null || route.page in 0..UInt.MAX_VALUE.toLong()
        return if (chapter != null && inRange) {
            Destination.Reader(ChapterId(chapter), route.page?.toUInt())
        } else {
            null
        }
    }

    private fun signInRoute(target: ReturnTarget?): SignInRoute {
        val (kind, book) = FlatFields.flatten(target)
        return SignInRoute(kind, book)
    }

    private fun signUpRoute(target: ReturnTarget?): SignUpRoute {
        val (kind, book) = FlatFields.flatten(target)
        return SignUpRoute(kind, book)
    }

    private fun mfaChallengeRoute(target: ReturnTarget?): MfaChallengeRoute {
        val (kind, book) = FlatFields.flatten(target)
        return MfaChallengeRoute(kind, book)
    }
}
