package com.gatuno.features.library

import androidx.lifecycle.viewModelScope
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.DownloadsAction
import com.gatuno.core.ffi.DownloadsPage
import com.gatuno.core.ffi.DownloadsPageListener
import com.gatuno.core.ffi.DownloadsPageState
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.core.ids.BookId
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.profileSummary
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.LibraryRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.stateIn

/**
 * The ViewModel of the library. The object of #986 owns the downloads, their order and the actions; this
 * only bridges it and closes it with the back-stack entry. The profile of the bar is watched beside it.
 */
class LibraryViewModel(
    core: Core,
    inputs: ScreenInputs<LibraryRoute>,
) : ScreenViewModel<LibraryRoute>(core, inputs) {
    private val page =
        handle(
            create = { core.library().openDownloads(DownloadsSort.LARGEST) },
            current = { it.state() },
            updates = { it.states() },
        )

    /** The downloads of the user, by book. */
    val state: StateFlow<DownloadsPageState> = page.state

    /** What the profile action shows (#415); null until the first summary arrives. */
    val profile: StateFlow<ProfileSummary?> =
        core
            .account()
            .profileSummary()
            .catch { refusal -> if (refusal !is ErrorCode) throw refusal }
            .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    internal fun send(command: LibraryCommand) = page.command(command.run)
}

/** One thing the page asks of the downloads object. [run] is the call it stands for. */
internal sealed class LibraryCommand(
    val run: DownloadsPage.() -> Unit,
) {
    /** The user is back on the page, whose rows are sorted again. */
    data object Arrange : LibraryCommand({ arrange() })

    /** The downloads again, after they could not be read. */
    data object Reload : LibraryCommand({ retry() })

    /** The notice was shown. */
    data object NoticeTold : LibraryCommand({ dismissNotice() })

    /** The rows by [sort]. */
    class SortBy(
        sort: DownloadsSort,
    ) : LibraryCommand({ setSort(sort) })

    /** [action] for every download of [book], or of all books. */
    class Act(
        action: DownloadsAction,
        book: BookId? = null,
    ) : LibraryCommand({ if (book == null) actOnAll(action) else actOnBook(book, action) })
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun DownloadsPage.states(): Flow<DownloadsPageState> =
    watchFlow { sink -> subscribeState(DownloadsPageRelay(sink)) }

private class DownloadsPageRelay(
    private val sink: WatchSink<DownloadsPageState>,
) : DownloadsPageListener {
    override fun value(state: DownloadsPageState) = sink.value(state)

    override fun closed() = sink.closed()
}
