package com.gatuno.core.stream

import com.gatuno.core.ffi.Account
import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.AppThemeListener
import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.AuthStateListener
import com.gatuno.core.ffi.Http
import com.gatuno.core.ffi.Preferences
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.core.ffi.ProfileSummaryListener
import com.gatuno.core.ffi.Reachability
import com.gatuno.core.ffi.ReachabilityListener
import com.gatuno.core.ffi.ReaderValues
import com.gatuno.core.ffi.ReaderValuesListener
import com.gatuno.core.ffi.Session
import kotlinx.coroutines.flow.Flow

/**
 * The auth state: signed out, or signed in with the user id and the roles. It holds no token.
 * See [watchFlow] for what the flow guarantees.
 */
fun Session.authState(): Flow<AuthState> = watchFlow { sink -> subscribeAuthState(AuthStateRelay(sink)) }

/** Whether the server answers. See [watchFlow] for what the flow guarantees. */
fun Http.reachability(): Flow<Reachability> = watchFlow { sink -> subscribeReachability(ReachabilityRelay(sink)) }

/**
 * What the profile action of a top bar shows: the guest, or the signed-in user with the display
 * name and the avatar URL, each null until it is known. See [watchFlow] for what the flow guarantees.
 */
fun Account.profileSummary(): Flow<ProfileSummary> =
    watchFlow { sink ->
        subscribeProfileSummary(ProfileSummaryRelay(sink))
    }

/** The theme choice of the app (`SET-C2`). See [watchFlow] for what the flow guarantees. */
fun Preferences.appTheme(): Flow<AppTheme> = watchFlow { sink -> subscribeAppTheme(AppThemeRelay(sink)) }

/**
 * Every reader value in one record, with where each stepped number sits in its range. See
 * [watchFlow] for what the flow guarantees.
 */
fun Preferences.readerValues(): Flow<ReaderValues> =
    watchFlow { sink ->
        subscribeReaderValues(ReaderValuesRelay(sink))
    }

private class AuthStateRelay(
    private val sink: WatchSink<AuthState>,
) : AuthStateListener {
    override fun value(state: AuthState) = sink.value(state)

    override fun closed() = sink.closed()
}

private class ReachabilityRelay(
    private val sink: WatchSink<Reachability>,
) : ReachabilityListener {
    override fun value(reachability: Reachability) = sink.value(reachability)

    override fun closed() = sink.closed()
}

private class ProfileSummaryRelay(
    private val sink: WatchSink<ProfileSummary>,
) : ProfileSummaryListener {
    override fun value(summary: ProfileSummary) = sink.value(summary)

    override fun closed() = sink.closed()
}

private class AppThemeRelay(
    private val sink: WatchSink<AppTheme>,
) : AppThemeListener {
    override fun value(theme: AppTheme) = sink.value(theme)

    override fun closed() = sink.closed()
}

private class ReaderValuesRelay(
    private val sink: WatchSink<ReaderValues>,
) : ReaderValuesListener {
    override fun value(values: ReaderValues) = sink.value(values)

    override fun closed() = sink.closed()
}
