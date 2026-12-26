package com.gatuno.core.device

import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal
import com.gatuno.core.R
import com.gatuno.core.ffi.CredentialFallback
import com.gatuno.core.ffi.PromptOutcome

/** The authentication sheet of the system, as the prompt port uses it. */
internal interface PromptSheets {
    /** Why no sheet can show now, or null when one can. */
    fun whyNot(fallback: CredentialFallback): PromptOutcome?

    /**
     * Shows a sheet; the main thread calls it. [onEnd] gets how it ended, on the main thread. A
     * wrong finger does not end a sheet: the user tries again in it.
     */
    fun open(
        fallback: CredentialFallback,
        onEnd: (PromptOutcome) -> Unit,
    ): OpenSheet
}

/** A sheet that was opened. */
internal fun interface OpenSheet {
    /** Asks the system to take the sheet away. It does nothing for one that ended. */
    fun dismiss()
}

/**
 * The sheet of the framework's `BiometricPrompt`.
 *
 * It is the framework's and not the one of androidx: every device of this app has it (minSdk 34,
 * ADR 0001), and it needs no `FragmentActivity`. The system draws it in a window of its own, so
 * it takes the application [context]: no Activity is kept while a sheet shows, and the sheet and
 * its answer outlive an Activity that a rotation recreates.
 */
internal class SystemPromptSheets(
    private val context: Context,
) : PromptSheets {
    /** No screen lock comes first: without one there is no biometric either, whatever is accepted. */
    override fun whyNot(fallback: CredentialFallback): PromptOutcome? {
        val manager = context.getSystemService(BiometricManager::class.java)
        val screenLock = manager.canAuthenticate(Authenticators.DEVICE_CREDENTIAL)
        if (screenLock != BiometricManager.BIOMETRIC_SUCCESS) return PromptOutcome.NO_SCREEN_LOCK
        return PromptOutcomes.ofCheck(manager.canAuthenticate(PromptOutcomes.authenticators(fallback)))
    }

    override fun open(
        fallback: CredentialFallback,
        onEnd: (PromptOutcome) -> Unit,
    ): OpenSheet {
        val signal = CancellationSignal()
        builder(fallback, onEnd).build().authenticate(signal, context.mainExecutor, Answers(fallback, onEnd))
        return OpenSheet(signal::cancel)
    }

    /** The system requires a button of the app exactly when it does not offer the screen lock itself. */
    private fun builder(
        fallback: CredentialFallback,
        onEnd: (PromptOutcome) -> Unit,
    ): BiometricPrompt.Builder {
        val builder =
            BiometricPrompt
                .Builder(context)
                .setTitle(context.getString(R.string.device_prompt_title))
                .setSubtitle(context.getString(R.string.device_prompt_reason))
                .setDescription(context.getString(hint(fallback)))
                .setAllowedAuthenticators(PromptOutcomes.authenticators(fallback))
        if (fallback == CredentialFallback.DENIED) {
            // The system tells this button to its listener only, never to the callback.
            builder.setNegativeButton(context.getString(R.string.device_prompt_cancel), context.mainExecutor) { _, _ ->
                onEnd(PromptOutcome.CANCELLED)
            }
        }
        return builder
    }

    private fun hint(fallback: CredentialFallback): Int =
        when (fallback) {
            CredentialFallback.ALLOWED -> R.string.device_prompt_hint_with_credential
            CredentialFallback.DENIED -> R.string.device_prompt_hint
        }

    /** The messages of the system are dropped: the outcome is all that leaves here. */
    private class Answers(
        private val fallback: CredentialFallback,
        private val onEnd: (PromptOutcome) -> Unit,
    ) : BiometricPrompt.AuthenticationCallback() {
        override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) =
            onEnd(PromptOutcomes.ofSuccess(result.authenticationType, fallback))

        override fun onAuthenticationError(
            errorCode: Int,
            errString: CharSequence?,
        ) = onEnd(PromptOutcomes.ofError(errorCode))
    }
}
