package com.gatuno.features.reader

import androidx.compose.animation.core.AnimationState
import androidx.compose.animation.core.DecayAnimationSpec
import androidx.compose.animation.core.animateDecay
import androidx.compose.foundation.gestures.FlingBehavior
import androidx.compose.foundation.gestures.ScrollScope
import kotlin.math.abs

/** What the list could not take of a step that ends a fling: it is at an end. */
private const val TAKEN_SHORT = 0.5f

/**
 * The fling of the page list, which knows how fast it goes. A list that is asked for another place
 * stops its fling, and a page that got its size must not do that: the fling goes on from [velocity].
 */
internal class KeptFling : FlingBehavior {
    var decay: DecayAnimationSpec<Float>? = null

    /** The pixels a second of the fling that runs; 0 with none. */
    var velocity = 0f
        private set

    private var cut = 0f

    /** Call it before the list is asked for another place, which stops the fling. */
    fun noteCut() {
        if (cut == 0f) cut = velocity
    }

    /** The speed of a fling that was stopped so, once; 0 when none was. */
    fun takeCut(): Float = cut.also { cut = 0f }

    override suspend fun ScrollScope.performFling(initialVelocity: Float): Float {
        val spec = decay ?: return initialVelocity
        var left = initialVelocity
        var last = 0f
        velocity = initialVelocity
        try {
            AnimationState(initialValue = 0f, initialVelocity = initialVelocity).animateDecay(spec) {
                val step = value - last
                val taken = scrollBy(step)
                last = value
                left = this.velocity
                this@KeptFling.velocity = left
                if (abs(step - taken) > TAKEN_SHORT) cancelAnimation()
            }
        } finally {
            velocity = 0f
        }
        return left
    }
}
