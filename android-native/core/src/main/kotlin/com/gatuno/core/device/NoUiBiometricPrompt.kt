package com.gatuno.core.device

import com.gatuno.core.ffi.BiometricPrompt
import com.gatuno.core.ffi.CredentialFallback
import com.gatuno.core.ffi.PromptOutcome

/**
 * The biometric prompt port until the `BiometricPrompt` shell of #430 exists: there is no UI
 * to show a prompt in, so every request answers "no UI".
 */
internal object NoUiBiometricPrompt : BiometricPrompt {
    override suspend fun prompt(fallback: CredentialFallback): PromptOutcome = PromptOutcome.NO_UI
}
