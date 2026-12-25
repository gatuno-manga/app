package com.gatuno.features.authentication

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.designsystem.components.molecules.FormMessage
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.authentication.components.molecules.FieldInput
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
