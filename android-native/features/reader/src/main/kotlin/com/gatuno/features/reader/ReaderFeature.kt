package com.gatuno.features.reader

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import com.gatuno.core.ffi.Destination
import com.gatuno.designsystem.reading.shown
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
 * navigator's, which the shell applies like the system Back. The frame
 * starts no forward navigation.
 */
@Composable
private fun ReaderScreenHost(context: ScreenContext) {
    val viewModel = screenViewModel<ReaderRoute, ReaderViewModel>(context.core, ::ReaderViewModel)
    val state by viewModel.state.collectAsState()
    val values by viewModel.values.collectAsState()
    val navigator = context.navigator
    ReaderSheets(values?.shown(), viewModel.writes, viewModel::change) { onOpenSettings ->
        val actions = ReaderActions(viewModel::retry, navigator::back, onOpenSettings)
        ReaderFrame(
            state = state,
            theme = values?.theme,
            actions = actions,
            slots = ReaderSlots(document = { DocumentPlaceholder(it, actions.onBack) }),
        )
    }
}
