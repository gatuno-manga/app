package com.gatuno.features.reader

import androidx.lifecycle.viewModelScope
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderScreen
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderValues
import com.gatuno.core.ids.ChapterId
import com.gatuno.core.stream.readerValues
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.reading.setting
import com.gatuno.designsystem.setting.SettingWrites
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn

/**
 * The ViewModel of the reader frame (#474), scoped to the back-stack entry of the reader
 * destination. It opens one reader object from the chapter id and the page of the route, shows
 * its state and finishes and closes it when the entry leaves the back stack. It keeps no chapter
 * state of its own: the frame draws [state], and the readers inside it take plain state.
 *
 * What is saved is the route, with the page the user is on ([savePage]); after process death
 * the ViewModel is built again from it and opens a new object.
 */
class ReaderViewModel(
    core: Core,
    inputs: ScreenInputs<ReaderRoute>,
) : ScreenViewModel<ReaderRoute>(core, inputs) {
    private val screen =
        handle(
            create = { route -> OpenReader(core.reader().open(ChapterId(route.chapterId), route.firstPage())) },
            current = { it.screen.state() },
            updates = { it.screen.states() },
        )

    /** What the frame shows. */
    val state: StateFlow<ReaderState> = screen.state

    /**
     * The reader values (#483): the theme, which every reader shares (`READ-C17`), and those of the
     * text reader and its sheets (#484). `null` until the first ones arrive, when the frame draws
     * the default theme. A change shows without reopening the chapter. A stream the core refuses
     * (its gate is closed) leaves them as they are.
     */
    val values: StateFlow<ReaderValues?> =
        core
            .preferences()
            .readerValues()
            .map<_, ReaderValues?> { it }
            .catch { refusal -> if (refusal !is ErrorCode) throw refusal }
            .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    /** Loads the chapter again: after "not ready", a failure, or in the offline state. */
    fun retry() = screen.command { it.screen.retry() }

    /** The writes of the sheets, and the failure they have to tell. */
    val writes = SettingWrites()

    /** Stores [change]. Taps are stored in their order, so each tap on a step button is one step. */
    fun change(change: ReadingChange) = command { writes.run(change.setting) { core.preferences().store(change) } }

    /** Saves the page the user is on, so a rebuilt screen opens there. It creates no object. */
    fun savePage(page: Int) = replaceInputs(route.copy(page = page.coerceAtLeast(0).toLong()))
}

/** The page a route opens at: 0 when none was given, never above what the core takes. */
private fun ReaderRoute.firstPage(): UInt = page.coerceIn(0L, UInt.MAX_VALUE.toLong()).toUInt()

/**
 * The reader object and its end. Closing a generated object only releases the handle, while the
 * session (its requests and downloads) ends with `finish`, so the ViewModel calls both. A core
 * that refuses `finish` has stopped every session already, and the handle is released all the same.
 */
internal class OpenReader(
    val screen: ReaderScreen,
) : AutoCloseable {
    override fun close() {
        try {
            screen.finish()
        } catch (_: ErrorCode) {
            // The gate refused: nothing is left to end.
        } finally {
            screen.close()
        }
    }
}
