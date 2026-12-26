package com.gatuno.features.authentication

import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.Clipboard
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.MfaSettingsActivity
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.core.ffi.MfaSettingsState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** What the MFA page does on a tap. */
@Immutable
internal data class MfaActions(
    val retry: () -> Unit,
    val setUp: () -> Unit,
    val openAuthenticator: () -> Unit,
    val copy: (String) -> Unit,
    val share: (String) -> Unit,
    val confirm: () -> Unit,
    val cancel: () -> Unit,
    val keep: (CodesKept) -> Unit,
    val done: () -> Unit,
    val askToReconfigure: () -> Unit,
    val reconfigure: () -> Unit,
    val askToDisable: () -> Unit,
    val disable: () -> Unit,
    val dismiss: () -> Unit,
    val type: (TypedCode) -> Unit,
    val sayWhyHeld: (MfaNotice) -> Unit,
)

/** A short notice of the page. */
internal enum class MfaNotice {
    /** No app opens the authenticator link. */
    NoAuthenticator,

    /** The backup codes are not saved yet, so back does not leave them. */
    CodesNotSaved,

    /** The set-up is being confirmed, so back waits. */
    Confirming,
}

@Composable
internal fun MfaNotice.text(): String =
    stringResource(
        when (this) {
            MfaNotice.NoAuthenticator -> R.string.authentication_mfa_no_authenticator_app
            MfaNotice.CodesNotSaved -> R.string.authentication_mfa_save_codes_first
            MfaNotice.Confirming -> R.string.authentication_mfa_confirming
        },
    )

/** What is around the page: the notices over it, the clipboard and the other apps. */
@Immutable
internal data class MfaSurroundings(
    val notices: SnackbarHostState,
    val clipboard: Clipboard,
    val apps: OtherApps,
    val scope: CoroutineScope,
    val texts: Map<MfaNotice, String>,
) {
    fun say(notice: MfaNotice) {
        scope.launch {
            // The newest one at once, and not after the ones before.
            quiet()
            notices.showSnackbar(texts.getValue(notice), duration = SnackbarDuration.Long)
        }
    }

    fun quiet() {
        notices.currentSnackbarData?.dismiss()
    }

    fun copy(text: String) {
        // Android 13 and later say that something was copied, and those are all the app runs on.
        scope.launch { clipboard.setClipEntry(secretClip(text)) }
    }
}

@Composable
internal fun rememberMfaSurroundings(apps: OtherApps): MfaSurroundings {
    val notices = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val clipboard = LocalClipboard.current
    val texts = MfaNotice.entries.associateWith { it.text() }
    return remember(apps, clipboard, texts) { MfaSurroundings(notices, clipboard, apps, scope, texts) }
}

internal fun MfaSettingsViewModel.actions(around: MfaSurroundings) =
    MfaActions(
        retry = ::retry,
        setUp = ::beginSetup,
        openAuthenticator = {
            openAuthenticator { link -> if (!around.apps.open(link)) around.say(MfaNotice.NoAuthenticator) }
        },
        copy = around::copy,
        share = around.apps::share,
        confirm = ::confirmSetup,
        cancel = ::cancelSetup,
        keep = {
            // The notice that asked for this may cover the button that is enabled now.
            around.quiet()
            keep(it)
        },
        done = ::codesSaved,
        askToReconfigure = ::askToReconfigure,
        reconfigure = ::reconfigure,
        askToDisable = ::askToDisable,
        disable = ::disable,
        dismiss = ::dismiss,
        type = { code = it },
        sayWhyHeld = around::say,
    )

/**
 * Why the user must not leave the page now, or null when they may: during a confirmation and with
 * the backup codes on screen, leaving would lose the codes.
 */
internal fun MfaSettingsState.heldBecause(): MfaNotice? =
    when {
        phase == MfaSettingsPhase.BackupCodes -> MfaNotice.CodesNotSaved
        phase != MfaSettingsPhase.Setup -> null
        activity == MfaSettingsActivity.CONFIRMING_SETUP -> MfaNotice.Confirming
        else -> null
    }

/**
 * What back does from a set-up in place of leaving the page, else null. It goes to the status, which
 * the core reads again: the page then tells that the second factor is off, or that it is on with
 * codes nobody saw.
 */
internal fun MfaActions.insteadOfBack(state: MfaSettingsState): (() -> Unit)? =
    cancel.takeIf { state.phase == MfaSettingsPhase.Setup }
