package com.gatuno.features.authentication

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.SignInNotice
import com.gatuno.designsystem.components.molecules.FormMessage
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.authentication.components.molecules.FieldInput
import com.gatuno.features.authentication.components.molecules.Notices
import com.gatuno.features.authentication.components.organisms.FormAction
import com.gatuno.features.authentication.components.organisms.SignInFields
import com.gatuno.features.authentication.components.organisms.SignInTyped
import com.gatuno.features.authentication.components.organisms.SubmitSection
import com.gatuno.features.authentication.components.templates.AuthPage
import com.gatuno.features.authentication.components.templates.FormPart
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.features.authentication.components.templates.KeepSubmitInView
import com.gatuno.features.authentication.components.templates.ShowProblem
import com.gatuno.features.authentication.components.templates.formPart
import kotlinx.coroutines.launch

/**
 * The sign-in screen (`AUTH-C1`) of a destination with [returnTo] as its input. It decides no
 * destination: a success goes to the "signed in" entry of the navigator, and an MFA answer opens
 * the challenge, both with the return target the screen was given.
 */
@Composable
fun SignInScreen(
    context: ScreenContext,
    returnTo: ReturnTarget?,
) {
    val viewModel = screenViewModel<SignInRoute, SignInViewModel>(context.core, ::SignInViewModel)
    val form by viewModel.form.collectAsState()
    // The email is saved with the entry; the password is only in the memory of the ViewModel.
    var email by rememberSaveable { mutableStateOf("") }
    AcceptedEffect(form.accepted, viewModel::acted) { it.leave(context.navigator, returnTo) }
    WithNotices(viewModel::takeNotice) {
        SignInPage(
            form = form,
            typed =
                SignInTyped(
                    email = FieldInput(email) { email = it },
                    password = FieldInput(viewModel.password.text) { viewModel.password = Password(it) },
                ),
            actions =
                SignInActions(
                    submit = { viewModel.submit(email) },
                    signUp = { context.navigator.open(Destination.SignUp(returnTo)) },
                    back = context.navigator::back,
                ),
        )
    }
}

/**
 * The page with the notice of the core over it: each time the screen comes in front it asks for one.
 * The core hands a notice out once, so a rotation does not show it again.
 */
@Composable
private fun WithNotices(
    onAsk: ((SignInNotice) -> Unit) -> Unit,
    content: @Composable () -> Unit,
) {
    val notices = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val expired = stringResource(R.string.authentication_mfa_error_challenge_expired)
    val ask by rememberUpdatedState(onAsk)
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        ask { notice ->
            val text =
                when (notice) {
                    SignInNotice.CHALLENGE_EXPIRED -> expired
                }
            scope.launch { notices.showSnackbar(text, duration = SnackbarDuration.Long) }
        }
    }
    Box {
        content()
        Notices(notices, Modifier.align(Alignment.BottomCenter).windowInsetsPadding(WindowInsets.safeDrawing))
    }
}

@Immutable
internal class SignInActions(
    val submit: () -> Unit,
    val signUp: () -> Unit,
    val back: () -> Unit,
)

/** The page, over plain data. */
@Composable
private fun SignInPage(
    form: SignInForm,
    typed: SignInTyped,
    actions: SignInActions,
) {
    val parts = remember { FormParts() }
    KeepSubmitInView(parts, FormPart.Password)
    ShowProblem(parts, form.submit, form.problem())
    AuthPage(stringResource(R.string.authentication_auth_sign_in_title), actions.back, parts) {
        SignInFields(form, typed, actions.submit, parts)
        form.failure?.let {
            FormMessage(
                failureMessage(it),
                Modifier.formPart(parts, FormPart.Message),
                it.messageKind(),
            )
        }
        SubmitSection(
            submit = FormAction(stringResource(R.string.authentication_auth_sign_in_button), actions.submit),
            link = FormAction(stringResource(R.string.authentication_auth_do_not_have_account), actions.signUp),
            activity = form.activity,
            modifier = Modifier.formPart(parts, FormPart.Submit),
        )
    }
}

private fun SignInForm.problem(): FormPart? =
    when {
        emailError != null -> FormPart.Email
        passwordError != null -> FormPart.Password
        failure != null -> FormPart.Message
        else -> null
    }
