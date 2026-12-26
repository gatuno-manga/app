package com.gatuno.app.shell

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner

/**
 * Runs [content] under a lifecycle that never goes above [max]. A tab that is not shown stays
 * composed, so its stack, its entries and its state stay alive (`HOME-C14`), but it is only
 * `CREATED`: its back callbacks are inactive, so a hidden tab never takes the back press.
 */
@Composable
internal fun LifecycleCap(
    max: Lifecycle.State,
    content: @Composable () -> Unit,
) {
    val parent = LocalLifecycleOwner.current
    val owner = remember(parent) { CappedOwner(parent) }
    SideEffect { owner.cap(max) }
    DisposableEffect(owner) {
        owner.attach()
        onDispose { owner.detach() }
    }
    CompositionLocalProvider(LocalLifecycleOwner provides owner, content = content)
}

private class CappedOwner(
    private val parent: LifecycleOwner,
) : LifecycleOwner,
    LifecycleEventObserver {
    private val registry = LifecycleRegistry.createUnsafe(this)
    private var max = Lifecycle.State.RESUMED

    override val lifecycle: Lifecycle get() = registry

    init {
        follow()
    }

    fun cap(state: Lifecycle.State) {
        max = state
        follow()
    }

    fun attach() = parent.lifecycle.addObserver(this)

    /** What was drawn under it is gone, but its stacks can live on: nothing of them stays above `CREATED`. */
    fun detach() {
        parent.lifecycle.removeObserver(this)
        cap(minOf(max, Lifecycle.State.CREATED))
    }

    override fun onStateChanged(
        source: LifecycleOwner,
        event: Lifecycle.Event,
    ) = follow()

    private fun follow() {
        val wanted = minOf(parent.lifecycle.currentState, max)
        if (registry.currentState != Lifecycle.State.DESTROYED) registry.currentState = wanted
    }
}
