package com.gatuno.app.shell

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.clearAndSetSemantics

/** Content a cover hides: out of focus and out of semantics, so a screen reader cannot reach it. */
internal fun Modifier.hiddenFromUser(): Modifier = focusProperties { canFocus = false }.clearAndSetSemantics {}

/**
 * Content of a tab that is not shown: composed, so its stack and state stay alive, but not drawn,
 * not touched, not focusable and out of semantics.
 */
internal fun Modifier.hidden(): Modifier =
    layout { measurable, constraints ->
        measurable.measure(constraints)
        layout(0, 0) {}
    }.hiddenFromUser()

/**
 * The global cover (`LOCK-C14`, `LOCK-A3`): opaque, above the stack, it takes touch, drops focus and
 * the keyboard when it appears and swallows back.
 */
@Composable
internal fun CoverSlot(content: (@Composable () -> Unit)?) {
    val focus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    LaunchedEffect(Unit) {
        focus.clearFocus(force = true)
        keyboard?.hide()
    }
    // Registered when the cover appears, so it is the newest callback and swallows back.
    BackHandler {}
    Box(
        Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .pointerInput(Unit) { detectTapGestures { } },
    ) {
        content?.invoke()
    }
}
