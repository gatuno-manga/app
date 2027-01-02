package com.gatuno.features.reader

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReaderBody
import com.gatuno.core.ffi.ReaderValues
import com.gatuno.designsystem.reading.shown
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen
import com.gatuno.featureapi.Navigator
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
 * navigator's, which the shell applies like the system Back. Previous and Next push a reader
 * (`READ-C12`), each once the ViewModel says so.
 */
@Composable
private fun ReaderScreenHost(context: ScreenContext) {
    val viewModel = screenViewModel<ReaderRoute, ReaderViewModel>(context.core, ::ReaderViewModel)
    val state by viewModel.state.collectAsState()
    val values by viewModel.values.collectAsState()
    val navigator = context.navigator
    Departures(viewModel, navigator)
    ReaderSheets(values?.shown(), viewModel.writes, viewModel::change) { onOpenSettings ->
        val actions =
            remember(viewModel, navigator, onOpenSettings) { actionsOf(viewModel, navigator, onOpenSettings) }
        ReaderFrame(
            state = state,
            theme = values?.theme,
            actions = actions,
            slots = slotsOf(viewModel, values, actions.onBack),
        )
    }
}

/** What draws the content of each type of chapter. */
private fun slotsOf(
    viewModel: ReaderViewModel,
    values: ReaderValues?,
    onBack: () -> Unit,
) = ReaderSlots(
    image = { chapter, events -> ImageReader(chapter, viewModel.pages, events) },
    text = { chapter, events ->
        if (chapter.body is ReaderBody.TextRefused) {
            TextTooLarge(onBack)
        } else {
            TextReader(chapter, values?.shown(), TextSession(viewModel.text, events))
        }
    },
    document = { chapter, _ -> DocumentPlaceholder(chapter, onBack) },
)

/** Back is the shell's, the settings sheet is the screen's, and the rest are commands of the ViewModel. */
private fun actionsOf(
    viewModel: ReaderViewModel,
    navigator: Navigator,
    onOpenSettings: () -> Unit,
) = ReaderActions(
    onRetry = viewModel::retry,
    onBack = navigator::back,
    onOpenSettings = onOpenSettings,
    onPrevious = viewModel::previous,
    onNext = viewModel::next,
    onPageVisible = viewModel::pageVisible,
    onScrolled = viewModel.scrolled,
    opensWhereLeft = viewModel.opensWhereLeft,
    onBackToBook = { navigator.open(Destination.BookDetails(it)) },
)

/**
 * Opens the neighbour the ViewModel asks for, and tells it when the screen is shown again. It opens
 * only while the screen is resumed: a save that ends while Back takes the screen away opens nothing,
 * and one that ends while the app is in the background opens its chapter on the way back.
 */
@Composable
private fun Departures(
    viewModel: ReaderViewModel,
    navigator: Navigator,
) {
    val leaving by viewModel.leaving.collectAsState()
    LifecycleResumeEffect(viewModel) {
        viewModel.shown()
        onPauseOrDispose {}
    }
    LifecycleResumeEffect(leaving) {
        leaving?.let {
            // With no page: the neighbour opens where it was left (`READ-R1`).
            navigator.open(Destination.Reader(it.chapterId, null))
            viewModel.left()
        }
        onPauseOrDispose {}
    }
}
