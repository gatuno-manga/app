package com.gatuno.features.reader

import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.featureapi.screen.screenViewModel

/** The reader feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). */
class ReaderFeature : FeatureEntry {
    override val id: String = "reader"

    override fun screen(destination: Destination): FeatureScreen? =
        if (destination is Destination.Reader) {
            { context -> ReaderScreenHost(context) }
        } else {
            null
        }
}

/**
 * The reader destination: its ViewModel is the one of the back-stack entry, and Back is the
 * system Back the shell applies (it pops, or goes home when nothing can pop, #398). The frame
 * starts no forward navigation.
 */
@Composable
private fun ReaderScreenHost(context: ScreenContext) {
    val viewModel = screenViewModel<ReaderRoute, ReaderViewModel>(context.core, ::ReaderViewModel)
    val state by viewModel.state.collectAsState()
    val theme by viewModel.theme.collectAsState()
    val dispatcher = LocalOnBackPressedDispatcherOwner.current?.onBackPressedDispatcher
    val actions = remember(viewModel, dispatcher) { ReaderActions(viewModel::retry) { dispatcher?.onBackPressed() } }
    ReaderFrame(state = state, theme = theme, actions = actions, slots = ReaderSlots())
}
