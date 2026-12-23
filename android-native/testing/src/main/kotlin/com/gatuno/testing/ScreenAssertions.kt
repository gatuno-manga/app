package com.gatuno.testing

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import com.gatuno.testing.fakes.FakeScreenObject
import org.robolectric.shadows.ShadowLooper

/**
 * The close check of a screen's ViewModel (#587): clears [viewModel], as removing its back-stack
 * entry does, and fails when one of [screens] (the fakes of the screen objects it created) is
 * still open, was closed more than once or still has a subscription to its state.
 *
 * A ViewModel with no screen object passes with no fake: the check then only clears it.
 */
fun assertClosesItsHandles(
    viewModel: ViewModel,
    vararg screens: FakeScreenObject<*>,
) {
    clear(viewModel)
    // A subscription is cancelled by the scope of the ViewModel, on the main thread.
    ShadowLooper.idleMainLooper()
    screens.forEachIndexed { index, screen ->
        val problem =
            when {
                !screen.closed -> "is still open"
                screen.closeCount > 1 -> "was closed ${screen.closeCount} times"
                screen.subscriptionCount > 0 -> "still has ${screen.subscriptionCount} subscription(s) to its state"
                else -> null
            }
        if (problem != null) throw AssertionError("Screen object $index $problem after its ViewModel was cleared.")
    }
}

/** Clears [viewModel] the way its owner does: through the store that holds it. */
private fun clear(viewModel: ViewModel) {
    val store = ViewModelStore()
    val existing =
        object : ViewModelProvider.Factory {
            override fun <T : ViewModel> create(modelClass: Class<T>): T = modelClass.cast(viewModel)!!
        }
    ViewModelProvider(store, existing)[viewModel.javaClass]
    store.clear()
}
