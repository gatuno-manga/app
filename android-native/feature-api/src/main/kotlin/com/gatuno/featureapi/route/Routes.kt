package com.gatuno.featureapi.route

import kotlinx.serialization.Serializable

/**
 * The Kotlin route of a destination: one type per variant of the UniFFI `Destination`, with the
 * same inputs. The UniFFI type is neither `Parcelable` nor `@Serializable`, so it cannot be a
 * navigation-compose route; these are. A new variant of `Destination` needs a type here and a
 * case in [DestinationCodec]. Fields are flat (see the codec for the rule).
 */
interface Route

/** What a screen asks the browse tab to focus when it opens. */
enum class LaunchFocusRoute { SEARCH, }

/** The eight sorts the browse tab offers. */
enum class BrowseSortRoute {
    ADDED_NEWEST,
    ADDED_OLDEST,
    TITLE_ASCENDING,
    TITLE_DESCENDING,
    UPDATED_NEWEST,
    UPDATED_OLDEST,
    PUBLISHED_NEWEST,
    PUBLISHED_OLDEST,
}

/** The kind of a return target; a book details target also carries a book id. */
enum class ReturnKind {
    REQUESTS_LIST,
    REQUEST_FORM,
    BOOK_DETAILS,
    PROFILE,
    MFA_SETTINGS,
}

/** The home screen. */
@Serializable
data object HomeRoute : Route

/** The library. */
@Serializable
data object LibraryRoute : Route

/**
 * The browse tab, with its launch intent flattened into [focus] and [sort]. [search] is not part of
 * the destination: the screen saves the typed text in it, so that it is there after process death.
 */
@Serializable
data class BrowseRoute(
    val focus: LaunchFocusRoute? = null,
    val sort: BrowseSortRoute? = null,
    val search: String? = null,
) : Route

/** The details of a book. */
@Serializable
data class BookDetailsRoute(
    val bookId: String,
) : Route

/**
 * The chapter reader. With no [page] the chapter opens where it was left (`READ-R1`); the reader saves
 * the page the user is on here, so that a rebuild after process death opens there.
 */
@Serializable
data class ReaderRoute(
    val chapterId: String,
    val page: Long? = null,
) : Route

/** The sign-in screen, with its return target flattened into [returnKind] and [returnBookId]. */
@Serializable
data class SignInRoute(
    val returnKind: ReturnKind? = null,
    val returnBookId: String? = null,
) : Route

/** The sign-up screen, with its return target flattened like [SignInRoute]. */
@Serializable
data class SignUpRoute(
    val returnKind: ReturnKind? = null,
    val returnBookId: String? = null,
) : Route

/** The MFA challenge screen. It has no token field: the token is never saved (#406). */
@Serializable
data class MfaChallengeRoute(
    val returnKind: ReturnKind? = null,
    val returnBookId: String? = null,
) : Route

/** The settings hub. */
@Serializable
data object SettingsHubRoute : Route

/** The appearance page. */
@Serializable
data object AppearanceRoute : Route

/** The page of the reader values. */
@Serializable
data object ReadingRoute : Route

/** The download rules page. */
@Serializable
data object DownloadRulesRoute : Route

/** The app lock page. */
@Serializable
data object AppLockRoute : Route

/** The MFA settings page. */
@Serializable
data object MfaSettingsRoute : Route

/** The profile page. */
@Serializable
data object ProfileRoute : Route

/** The certificates page. */
@Serializable
data object CertificatesRoute : Route

/** The about page. */
@Serializable
data object AboutRoute : Route

/** The requests list. */
@Serializable
data object RequestsListRoute : Route

/** The request form. */
@Serializable
data object RequestFormRoute : Route

/** The welcome screen. */
@Serializable
data object WelcomeRoute : Route

/** The error destination. */
@Serializable
data object FailureRoute : Route
