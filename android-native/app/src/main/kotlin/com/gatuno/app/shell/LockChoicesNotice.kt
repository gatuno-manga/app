package com.gatuno.app.shell

import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.app.R
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LockChoices
import com.gatuno.core.ffi.LockEnabled
import com.gatuno.core.stream.choices
import com.gatuno.core.stream.lockEnabled
import com.gatuno.designsystem.components.molecules.AppSnackbarHost
import kotlinx.coroutines.flow.catch

/** What is said over the foot of the tab area, above [foot]. */
@Composable
internal fun BoxScope.TabNotice(
    deps: ShellDeps,
    foot: WindowInsets,
) {
    val modifier = Modifier.align(Alignment.BottomCenter).windowInsetsPadding(foot)
    deps.requests?.let { LockChoicesNotice(deps.core, it, modifier) }
}

/**
 * Says after an unlock that a choice of the app lock went back to its default, and leads to the
 * page of the lock (#980). It is part of the tab area, which is not composed under the lock cover.
 *
 * It shows while the lock is on: the page shows the choices only then, so that is where it leads to
 * something. It stays until it is answered, or until the page showed the same. The core keeps both,
 * and says it again after a later loss; one that the lock covered was not answered.
 */
@Composable
internal fun LockChoicesNotice(
    core: Core,
    requests: OpenRequests,
    modifier: Modifier = Modifier,
) {
    val replaced =
        remember(core) {
            core.appLock().choices().catch { refusal -> if (refusal !is ErrorCode) throw refusal }
        }
    val lock =
        remember(core) {
            core.app().lockEnabled().catch { refusal -> if (refusal !is ErrorCode) throw refusal }
        }
    val choices by replaced.collectAsState(LockChoices.KEPT)
    val enabled by lock.collectAsState(LockEnabled.DISABLED)
    val notices = remember { SnackbarHostState() }
    val message = stringResource(R.string.app_shell_lock_choices_replaced)
    val review = stringResource(R.string.app_shell_lock_choices_review)
    val due = choices == LockChoices.REPLACED && enabled == LockEnabled.ENABLED
    LaunchedEffect(due, message) {
        if (due) {
            val answer =
                notices.showSnackbar(message, review, withDismissAction = true, SnackbarDuration.Indefinite)
            answer(core)
            if (answer == SnackbarResult.ActionPerformed) requests.ask(Destination.AppLock)
        }
    }
    AppSnackbarHost(notices, modifier)
}

/** A core that refuses every command keeps no answer. */
private fun answer(core: Core) {
    try {
        core.appLock().answerChoices()
    } catch (_: ErrorCode) {
        // The notice shows again when the core answers.
    }
}
