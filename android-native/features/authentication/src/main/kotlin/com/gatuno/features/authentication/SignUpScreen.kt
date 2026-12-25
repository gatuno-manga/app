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
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.designsystem.components.molecules.FormMessage
import com.gatuno.designsystem.components.molecules.FormMessageKind
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.SignUpRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.authentication.components.molecules.FieldInput
import com.gatuno.features.authentication.components.organisms.FormAction
import com.gatuno.features.authentication.components.organisms.SignUpFields
import com.gatuno.features.authentication.components.organisms.SignUpTyped
import com.gatuno.features.authentication.components.organisms.SubmitSection
import com.gatuno.features.authentication.components.templates.AuthPage
import com.gatuno.features.authentication.components.templates.FormPart
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.features.authentication.components.templates.KeepSubmitInView
import com.gatuno.features.authentication.components.templates.ShowProblem
import com.gatuno.features.authentication.components.templates.formPart

/** The sign-up screen (`AUTH-C3`) of a destination with [returnTo] as its input; see [SignInScreen]. */
@Composable
fun SignUpScreen(
    context: ScreenContext,
    returnTo: ReturnTarget?,
) {
    val viewModel = screenViewModel<SignUpRoute, SignUpViewModel>(context.core, ::SignUpViewModel)
    val form by viewModel.form.collectAsState()
    // The email is saved with the entry; the passwords are only in the memory of the ViewModel.
    var email by rememberSaveable { mutableStateOf("") }
    AcceptedEffect(form.accepted, viewModel::acted) { it.leave(context.navigator, returnTo) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { viewModel.inFront() }
    SignUpPage(
        form = form,
        typed =
            SignUpTyped(
                email = FieldInput(email) { email = it },
                password = FieldInput(viewModel.password.text) { viewModel.password = Password(it) },
                confirmation = FieldInput(viewModel.confirmation.text) { viewModel.confirmation = Password(it) },
            ),
        actions =
            SignUpActions(
                submit = { viewModel.submit(email) },
                signIn = {
                    if (!viewModel.savesBeforeSignIn()) context.navigator.open(Destination.SignIn(returnTo))
                },
                back = context.navigator::back,
            ),
    )
}

@Immutable
internal class SignUpActions(
    val submit: () -> Unit,
    val signIn: () -> Unit,
    val back: () -> Unit,
)

/** The page, over plain data. */
@Composable
private fun SignUpPage(
    form: SignUpForm,
    typed: SignUpTyped,
    actions: SignUpActions,
) {
    val parts = remember { FormParts() }
    KeepSubmitInView(parts, FormPart.Confirmation)
    ShowProblem(parts, form.submit, form.problem())
    AuthPage(stringResource(R.string.authentication_auth_sign_up_title), actions.back, parts) {
        SignUpFields(form, typed, actions.submit, parts)
        signUpMessage(form)?.let {
            FormMessage(
                it,
                Modifier.formPart(parts, FormPart.Message),
                form.failure?.messageKind() ?: FormMessageKind.Error,
            )
        }
        SignUpSubmit(form, actions, Modifier.formPart(parts, FormPart.Submit))
    }
}

/**
 * The submit button and the link. Once the account exists another sign-up would be refused, so
 * sign-in takes their place; when it may exist, sign-in comes first and another sign-up second.
 */
@Composable
private fun SignUpSubmit(
    form: SignUpForm,
    actions: SignUpActions,
    modifier: Modifier = Modifier,
) {
    val signIn = FormAction(stringResource(R.string.authentication_auth_sign_in_button), actions.signIn)
    val create = FormAction(stringResource(R.string.authentication_auth_create_account_button), actions.submit)
    val toSignIn = FormAction(stringResource(R.string.authentication_auth_already_have_account), actions.signIn)
    when (form.account) {
        AccountStage.None, AccountStage.Challenged -> SubmitSection(create, toSignIn, form.activity, modifier)
        AccountStage.Unconfirmed -> SubmitSection(signIn, create, form.activity, modifier)
        AccountStage.Created -> SubmitSection(signIn, link = null, FormActivity.IDLE, modifier)
    }
}

/** What failed; what is known of the account comes first, so nobody signs up again for nothing. */
@Composable
private fun signUpMessage(form: SignUpForm): String? {
    val reason = form.failure?.let { failureMessage(it) }
    return when (form.account) {
        AccountStage.None, AccountStage.Challenged -> reason
        AccountStage.Unconfirmed -> stringResource(R.string.authentication_form_account_unconfirmed)
        AccountStage.Created ->
            reason?.let { stringResource(R.string.authentication_form_account_created_failed, it) }
                ?: stringResource(R.string.authentication_form_account_created)
    }
}

/** Whether [signUpMessage] has something to say. */
private fun SignUpForm.signUpSays(): Boolean =
    failure != null || account == AccountStage.Created || account == AccountStage.Unconfirmed

private fun SignUpForm.problem(): FormPart? =
    when {
        emailError != null -> FormPart.Email
        passwordError != null -> FormPart.Password
        confirmationError != null -> FormPart.Confirmation
        signUpSays() -> FormPart.Message
        else -> null
    }
