package com.gatuno.core.device

import android.app.Activity
import android.content.Context
import android.view.View
import android.view.inspector.WindowInspector
import com.gatuno.core.ffi.BiometricPrompt
import com.gatuno.core.ffi.CredentialFallback
import com.gatuno.core.ffi.PromptOutcome
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The biometric prompt port of `gatuno-device` over the sheet of the system (#430).
 *
 * Rust calls it from a thread of its runtime, one call at a time (the gate of `device`). A call
 * suspends until the sheet ended and never blocks a thread. It looks [resumedActivity] up on the
 * [main] thread right before it shows the sheet, so the Activity cannot pause in between, and
 * keeps none. With none it shows nothing and answers [PromptOutcome.NO_UI].
 *
 * Each call has exactly one outcome, the first one that comes, and its own place to put it: what
 * the system says later about an older sheet reaches nobody. Only an authentication the system
 * reports is a success.
 *
 * The system ends its sheet when the user leaves the app, and keeps it over a rotation. If it
 * loses a sheet and never answers (its UI crashed), the app is in front with the focus again:
 * after [LOST_AFTER_MS] of that the call ends as [PromptOutcome.FAILED], so that the gate is free
 * and the user can try again.
 */
internal class SystemBiometricPrompt(
    private val sheets: PromptSheets,
    private val resumedActivity: () -> Activity?,
    private val main: CoroutineDispatcher,
) : BiometricPrompt {
    /** The port of the process, over the holder the application class registers. */
    constructor(context: Context) : this(
        SystemPromptSheets(context.applicationContext),
        ResumedActivityHolder::current,
        Dispatchers.Main,
    )

    override suspend fun prompt(fallback: CredentialFallback): PromptOutcome {
        val whyNot = sheets.whyNot(fallback)
        return withContext(main) {
            if (resumedActivity() == null) PromptOutcome.NO_UI else whyNot ?: show(fallback)
        }
    }

    /** Rust drops the call when `Core` goes away: the sheet goes with it. */
    private suspend fun show(fallback: CredentialFallback): PromptOutcome =
        coroutineScope {
            val end = CompletableDeferred<PromptOutcome>()
            val sheet = sheets.open(fallback) { end.complete(it) }
            val lost =
                launch {
                    awaitLostSheet()
                    end.complete(PromptOutcome.FAILED)
                }
            try {
                end.await()
            } finally {
                lost.cancel()
                sheet.dismiss()
            }
        }

    /**
     * Returns once the app had the focus, which a sheet takes from it, for [LOST_AFTER_MS] in a
     * row. Any window of the app counts: a dialog over the Activity holds the focus in its place.
     */
    private suspend fun awaitLostSheet() {
        var focused = 0L
        while (focused < LOST_AFTER_MS) {
            delay(LOOK_EVERY_MS)
            focused = if (appHasFocus()) focused + LOOK_EVERY_MS else 0L
        }
    }

    private fun appHasFocus(): Boolean =
        resumedActivity() != null && WindowInspector.getGlobalWindowViews().any(View::hasWindowFocus)

    internal companion object {
        const val LOST_AFTER_MS = 30_000L
        const val LOOK_EVERY_MS = 1_000L
    }
}
