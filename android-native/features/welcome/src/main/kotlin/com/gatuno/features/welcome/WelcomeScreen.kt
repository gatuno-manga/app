package com.gatuno.features.welcome

import androidx.annotation.StringRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.AppTextField
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.atoms.FieldMode
import com.gatuno.designsystem.components.atoms.TextFieldOptions
import com.gatuno.designsystem.error.messageRes
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.featureapi.Relaunch
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.WelcomeRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.designsystem.R as DesignR

/** The form column is 480 dp at most, side padding included (`WELC-C10`). */
private val FormMaxWidth = 480.dp
private val LogoSize = 80.dp

/** The welcome screen of a destination: the ViewModel of its back-stack entry and the form. */
@Composable
fun WelcomeScreen(context: ScreenContext) {
    val viewModel = screenViewModel<WelcomeRoute, WelcomeViewModel>(context.core, ::WelcomeViewModel)
    val state by viewModel.state.collectAsState()
    var typed by rememberSaveable { mutableStateOf("") }
    LaunchedEffect(viewModel) { viewModel.restore(typed) }
    WelcomeForm(
        state = state,
        onUrlChange = {
            typed = it
            viewModel.urlChanged(it)
        },
        onConnect = viewModel::connect,
        onRestart = { context.relaunch.relaunch(Relaunch.SAME_PLACE) },
    )
}

/** The form, over plain state and callbacks. */
@Composable
internal fun WelcomeForm(
    state: WelcomeState,
    onUrlChange: (String) -> Unit,
    onConnect: () -> Unit,
    onRestart: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier =
            modifier
                .fillMaxSize()
                .background(MaterialTheme.colorScheme.background)
                .windowInsetsPadding(WindowInsets.safeDrawing),
        contentAlignment = Alignment.Center,
    ) {
        FormColumn {
            Header()
            UrlField(state, onUrlChange, onConnect)
            AppButton(
                label = ButtonLabel(stringResource(R.string.welcome_connect_button)),
                onClick = onConnect,
                modifier = Modifier.fillMaxWidth(),
                state = if (state.connecting) ButtonState.Loading else ButtonState.Enabled,
            )
            if (state.failure.isUntrustedCertificate()) RestartButton(onRestart)
        }
    }
}

@Composable
private fun RestartButton(onClick: () -> Unit) =
    AppOutlinedButton(
        label = ButtonLabel(stringResource(DesignR.string.error_restart)),
        onClick = onClick,
        modifier = Modifier.fillMaxWidth(),
    )

/** The centred, scrollable column of at most [FormMaxWidth] that holds the form. */
@Composable
private fun FormColumn(content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier =
            Modifier
                .widthIn(max = FormMaxWidth)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(GatunoSpacing.x2l),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
        content = content,
    )
}

@Composable
private fun Header() {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Image(
            painter = painterResource(DesignR.drawable.gatuno_logo),
            contentDescription = null,
            modifier = Modifier.size(LogoSize),
        )
        Spacer(Modifier.height(GatunoSpacing.lg))
        Text(
            text = stringResource(R.string.welcome_welcome_title),
            modifier = Modifier.semantics { heading() },
            style = MaterialTheme.typography.headlineMedium,
            color = MaterialTheme.colorScheme.onBackground,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(GatunoSpacing.sm))
        Text(
            text = stringResource(R.string.welcome_welcome_instructions),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onBackground,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun UrlField(
    state: WelcomeState,
    onUrlChange: (String) -> Unit,
    onConnect: () -> Unit,
) {
    val message = state.failure?.let { stringResource(it.messageRes()) }
    AppTextField(
        value = state.url,
        onValueChange = onUrlChange,
        label = stringResource(R.string.welcome_url_label),
        modifier = Modifier.fillMaxWidth(),
        options =
            TextFieldOptions(
                hint = stringResource(R.string.welcome_url_hint),
                errorText = message,
                keyboardType = KeyboardType.Uri,
                imeAction = ImeAction.Go,
                onImeAction = onConnect,
                mode = if (state.connecting) FieldMode.Disabled else FieldMode.Enabled,
            ),
    )
}

private fun WelcomeFailure?.isUntrustedCertificate(): Boolean =
    this == WelcomeFailure.Tls || (this as? WelcomeFailure.Shared)?.code is ErrorCode.Tls

/** The string of a failure. The `when` is exhaustive: a new case does not compile without one. */
@StringRes
internal fun WelcomeFailure.messageRes(): Int =
    when (this) {
        WelcomeFailure.InvalidUrl -> R.string.welcome_error_invalid_url
        WelcomeFailure.Unreachable -> R.string.welcome_error_unreachable
        WelcomeFailure.NotGatunoServer -> R.string.welcome_error_not_gatuno
        WelcomeFailure.Tls -> R.string.welcome_error_tls
        WelcomeFailure.Redirected -> R.string.welcome_error_redirected
        WelcomeFailure.RedirectedToHttps -> R.string.welcome_error_redirected_https
        WelcomeFailure.ServerTooOld -> R.string.welcome_error_server_too_old
        WelcomeFailure.AlreadySet -> R.string.welcome_error_already_set
        WelcomeFailure.CouldNotSave -> R.string.welcome_error_could_not_save
        is WelcomeFailure.Shared -> code.messageRes()
    }
