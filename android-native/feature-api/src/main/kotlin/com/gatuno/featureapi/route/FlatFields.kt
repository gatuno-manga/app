package com.gatuno.featureapi.route

import com.gatuno.core.ffi.BrowseSort
import com.gatuno.core.ffi.LaunchFocus
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ids.BookId

/** The flat fields of a route and the nested closed types they stand for (see [DestinationCodec]). */
internal object FlatFields {
    fun browseRoute(launch: LaunchIntent): BrowseRoute =
        BrowseRoute(
            focus =
                when (launch.focus) {
                    LaunchFocus.SEARCH -> LaunchFocusRoute.SEARCH
                    null -> null
                },
            sort = launch.sort?.let(::sortRoute),
        )

    private fun sortRoute(sort: BrowseSort): BrowseSortRoute =
        when (sort) {
            BrowseSort.ADDED_NEWEST -> BrowseSortRoute.ADDED_NEWEST
            BrowseSort.ADDED_OLDEST -> BrowseSortRoute.ADDED_OLDEST
            BrowseSort.TITLE_ASCENDING -> BrowseSortRoute.TITLE_ASCENDING
            BrowseSort.TITLE_DESCENDING -> BrowseSortRoute.TITLE_DESCENDING
            BrowseSort.UPDATED_NEWEST -> BrowseSortRoute.UPDATED_NEWEST
            BrowseSort.UPDATED_OLDEST -> BrowseSortRoute.UPDATED_OLDEST
            BrowseSort.PUBLISHED_NEWEST -> BrowseSortRoute.PUBLISHED_NEWEST
            BrowseSort.PUBLISHED_OLDEST -> BrowseSortRoute.PUBLISHED_OLDEST
        }

    fun launchIntent(route: BrowseRoute): LaunchIntent =
        LaunchIntent(
            focus =
                when (route.focus) {
                    LaunchFocusRoute.SEARCH -> LaunchFocus.SEARCH
                    null -> null
                },
            sort =
                when (route.sort) {
                    BrowseSortRoute.ADDED_NEWEST -> BrowseSort.ADDED_NEWEST
                    BrowseSortRoute.ADDED_OLDEST -> BrowseSort.ADDED_OLDEST
                    BrowseSortRoute.TITLE_ASCENDING -> BrowseSort.TITLE_ASCENDING
                    BrowseSortRoute.TITLE_DESCENDING -> BrowseSort.TITLE_DESCENDING
                    BrowseSortRoute.UPDATED_NEWEST -> BrowseSort.UPDATED_NEWEST
                    BrowseSortRoute.UPDATED_OLDEST -> BrowseSort.UPDATED_OLDEST
                    BrowseSortRoute.PUBLISHED_NEWEST -> BrowseSort.PUBLISHED_NEWEST
                    BrowseSortRoute.PUBLISHED_OLDEST -> BrowseSort.PUBLISHED_OLDEST
                    null -> null
                },
        )

    fun flatten(target: ReturnTarget?): Pair<ReturnKind?, String?> =
        when (target) {
            null -> null to null
            ReturnTarget.RequestsList -> ReturnKind.REQUESTS_LIST to null
            ReturnTarget.RequestForm -> ReturnKind.REQUEST_FORM to null
            is ReturnTarget.BookDetails -> ReturnKind.BOOK_DETAILS to target.bookId.value
            ReturnTarget.Profile -> ReturnKind.PROFILE to null
            ReturnTarget.MfaSettings -> ReturnKind.MFA_SETTINGS to null
        }

    /** The return target of the flat fields: `null` when they do not convert, a [Decoded] otherwise. */
    fun returnTarget(
        kind: ReturnKind?,
        bookId: String?,
    ): Decoded? =
        when (kind) {
            null -> Decoded(null)
            ReturnKind.REQUESTS_LIST -> Decoded(ReturnTarget.RequestsList)
            ReturnKind.REQUEST_FORM -> Decoded(ReturnTarget.RequestForm)
            ReturnKind.BOOK_DETAILS ->
                bookId?.let(::uuid)?.let { Decoded(ReturnTarget.BookDetails(BookId(it))) }
            ReturnKind.PROFILE -> Decoded(ReturnTarget.Profile)
            ReturnKind.MFA_SETTINGS -> Decoded(ReturnTarget.MfaSettings)
        }

    /** A decoded optional return target, so that "no target" is not mistaken for "does not convert". */
    class Decoded(
        val value: ReturnTarget?,
    )

    private val uuidShape = Regex("[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}")

    /** The id newtype rule of the Rust core: a hyphenated UUID, kept lowercase. */
    fun uuid(text: String): String? = text.takeIf { uuidShape.matches(it) }?.lowercase()
}
