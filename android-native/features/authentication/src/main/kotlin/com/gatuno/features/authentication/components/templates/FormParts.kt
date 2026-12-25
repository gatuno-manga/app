package com.gatuno.features.authentication.components.templates

import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp

/** A field and the submit button under it, with a large font. */
private val FieldAndSubmitHeight = 200.dp

/** A part of a form that is scrolled to or takes the focus. */
internal enum class FormPart {
    Email,
    Password,
    Confirmation,
    Code,
    Message,
    Submit,
}

/** Where the parts of a form are, and the height the window leaves them. */
@Stable
internal class FormParts {
    private val focuses = FormPart.entries.associateWith { FocusRequester() }
    private val requesters = FormPart.entries.associateWith { BringIntoViewRequester() }

    var viewportHeight by mutableIntStateOf(0)

    /** Whether the last field, whose keyboard action submits, has the focus. */
    var lastFieldFocused by mutableStateOf(false)

    fun requester(part: FormPart): BringIntoViewRequester = requesters.getValue(part)

    fun focusRequester(part: FormPart): FocusRequester = focuses.getValue(part)

    suspend fun show(part: FormPart) = requester(part).bringIntoView()

    fun focus(part: FormPart) {
        focusRequester(part).requestFocus()
    }
}

/** Marks the node as [part] of the form. */
internal fun Modifier.formPart(
    parts: FormParts,
    part: FormPart,
): Modifier = bringIntoViewRequester(parts.requester(part))

/** Marks the node as the field [part] of the form, so the field before it can hand it the focus. */
internal fun Modifier.formField(
    parts: FormParts,
    part: FormPart,
): Modifier = formPart(parts, part).focusRequester(parts.focusRequester(part))

/**
 * Keeps the submit button in view with the last field when the keyboard takes its room (#235).
 * The field comes second, so it wins where both do not fit. In a window too short for the two, such
 * as a phone in landscape, only the field is brought in: it can be below the edge when it is tapped.
 */
@Composable
internal fun KeepSubmitInView(
    parts: FormParts,
    lastField: FormPart,
) {
    val tallEnough = parts.viewportHeight >= with(LocalDensity.current) { FieldAndSubmitHeight.roundToPx() }
    LaunchedEffect(parts, lastField, parts.viewportHeight, parts.lastFieldFocused) {
        if (!parts.lastFieldFocused) return@LaunchedEffect
        if (tallEnough) parts.show(FormPart.Submit)
        parts.show(lastField)
    }
}

/**
 * Shows what is wrong once per [submit] that got an answer: it may be out of view, so it is scrolled
 * to, and a field takes the focus. The submit button is brought in first, so it stays in view where
 * both fit. A rotation does not move the focus again. [focus] is for a message that asks to type again.
 */
@Composable
internal fun ShowProblem(
    parts: FormParts,
    submit: Int,
    problem: FormPart?,
    focus: FormPart? = problem.takeUnless { it == FormPart.Message },
) {
    var answered by rememberSaveable { mutableIntStateOf(0) }
    LaunchedEffect(parts, submit, problem, focus) {
        // Process death keeps the saved number and starts the submits again at 0.
        if (submit == 0) answered = 0
        if (submit == answered || problem == null) return@LaunchedEffect
        answered = submit
        focus?.let(parts::focus)
        parts.show(FormPart.Submit)
        parts.show(problem)
    }
}
