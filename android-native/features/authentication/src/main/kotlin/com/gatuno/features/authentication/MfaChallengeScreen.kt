package com.gatuno.features.authentication

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalAutofillManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.withResumed
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.designsystem.components.molecules.FormMessage
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.MfaChallengeRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.authentication.components.molecules.CodeField
import com.gatuno.features.authentication.components.molecules.CodeInput
import com.gatuno.features.authentication.components.molecules.CodeKind
import com.gatuno.features.authentication.components.molecules.fieldMode
import com.gatuno.features.authentication.components.organisms.FormAction
import com.gatuno.features.authentication.components.organisms.SubmitSection
import com.gatuno.features.authentication.components.templates.AuthFrame
import com.gatuno.features.authentication.components.templates.FormPart
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.features.authentication.components.templates.KeepSubmitInView
import com.gatuno.features.authentication.components.templates.ShowProblem
import com.gatuno.features.authentication.components.templates.formField
import com.gatuno.features.authentication.components.templates.formPart

/**
 * The MFA challenge (`AUTH-R3`, `AUTH-C9`) of a destination with [returnTo] as its input. The token
 * of the challenge stays in the core and is no part of the navigation, so after process death there
 * is no challenge and the screen asks for back: sign-in is under it.
 */
@Composable
fun MfaChallengeScreen(
    context: ScreenContext,
    returnTo: ReturnTarget?,
) {
    val viewModel = screenViewModel<MfaChallengeRoute, MfaChallengeViewModel>(context.core, ::MfaChallengeViewModel)
    val form by viewModel.form.collectAsState()
    val autofill = LocalAutofillManager.current
    // A code works once: the password manager is never asked to save one.
    CancelOnLeave { autofill?.cancel() }
    EndEffect(form.news, viewModel::acted) { it.leave(context.navigator, returnTo) }
    MfaChallengePage(
        form = form,
        input = CodeInput(viewModel.code, viewModel::verify) { viewModel.code = it },
        onBack = context.navigator::back,
    )
}

private fun ChallengeEnd.leave(
    navigator: Navigator,
    returnTo: ReturnTarget?,
) = when (this) {
    ChallengeEnd.SignedIn -> navigator.signedIn(returnTo)
    ChallengeEnd.Gone -> navigator.back()
}

/**
 * Leaves the screen once. Back waits until the screen is in front: the shell drops a back while the
 * app lock covers it or while a transition runs.
 */
@Composable
private fun EndEffect(
    news: ChallengeEnd?,
    onUse: () -> Unit,
    onEnd: (ChallengeEnd) -> Unit,
) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val act by rememberUpdatedState(onEnd)
    val mark by rememberUpdatedState(onUse)
    LaunchedEffect(news, lifecycle) {
        if (news == null) return@LaunchedEffect
        if (news == ChallengeEnd.Gone) lifecycle.withResumed {}
        mark()
        act(news)
    }
}

/** The page, over plain data. With no challenge only the back arrow is left. */
@Composable
private fun MfaChallengePage(
    form: ChallengeForm,
    input: CodeInput,
    onBack: () -> Unit,
) {
    val parts = remember { FormParts() }
    AuthFrame(onBack, parts) {
        if (form.end == ChallengeEnd.Gone) return@AuthFrame
        KeepSubmitInView(parts, FormPart.Code)
        ShowProblem(parts, form.submit, form.problem(), form.focusAfter())
        FocusOnOpen(parts)
        ChallengeHeader()
        ChallengeCode(form, input, parts)
        form.formFailure()?.let {
            FormMessage(codeFailureMessage(it), Modifier.formPart(parts, FormPart.Message), it.messageKind())
        }
        SubmitSection(
            submit = FormAction(stringResource(R.string.authentication_mfa_verify_button), input.onSubmit),
            link = null,
            activity = form.activity,
            modifier = Modifier.formPart(parts, FormPart.Submit),
        )
    }
}

/** One field for both kinds of code. */
@Composable
private fun ChallengeCode(
    form: ChallengeForm,
    input: CodeInput,
    parts: FormParts,
) {
    CodeField(
        input = input,
        error = form.fieldErrorRes()?.let { stringResource(it) },
        kind = CodeKind.TotpOrBackup,
        mode = form.activity.fieldMode(),
        modifier = Modifier.formField(parts, FormPart.Code).onFocusChanged { parts.lastFieldFocused = it.isFocused },
    )
}

@Composable
private fun ChallengeHeader() {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        Text(
            text = stringResource(R.string.authentication_mfa_challenge_title),
            modifier = Modifier.fillMaxWidth().semantics { heading() },
            style = MaterialTheme.typography.headlineSmall,
            textAlign = TextAlign.Center,
        )
        Text(
            text = stringResource(R.string.authentication_mfa_challenge_description),
            modifier = Modifier.fillMaxWidth(),
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
    }
}

/** The field takes the focus when the challenge opens (`AUTH-A4`), and not again after a rotation. */
@Composable
private fun FocusOnOpen(parts: FormParts) {
    var focused by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(parts) {
        if (!focused) parts.focus(FormPart.Code)
        focused = true
    }
}

private fun ChallengeForm.problem(): FormPart? =
    when {
        fieldErrorRes() != null -> FormPart.Code
        failure != null -> FormPart.Message
        else -> null
    }

/** The code that has to be typed again is selected already: a tap into the field would undo that. */
private fun ChallengeForm.focusAfter(): FormPart? =
    FormPart.Code.takeIf { fieldErrorRes() != null || failure?.needsAnotherCode() == true }
