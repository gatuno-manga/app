package com.gatuno.features.authentication.components.molecules

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.platform.LocalAutofillManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import com.gatuno.designsystem.components.atoms.AppTextField
import com.gatuno.designsystem.components.atoms.FieldMode
import com.gatuno.designsystem.components.atoms.TextFieldOptions
import com.gatuno.features.authentication.TypedCode
import com.gatuno.designsystem.R as DesignR

/** A code that works once (`AUTH-C9`): of a message, as Flutter asked for it, or of an authenticator app. */
internal val OneTimeCode: ContentType = ContentType.SmsOtpCode + ContentType("2faAppOTPCode")

/** The typed code, who is told a change and what the keyboard sends. Not a data class: it would print it. */
@Immutable
internal class CodeInput(
    val code: TypedCode,
    val onSubmit: () -> Unit,
    val onChange: (TypedCode) -> Unit,
)

/**
 * Which codes a field takes. The keyboards are the ones for passwords, which suggest and learn
 * nothing; the code itself is not masked.
 */
internal enum class CodeKind(
    val keyboard: KeyboardType,
) {
    /** The digits of an authenticator, or a backup code, which has letters. */
    TotpOrBackup(KeyboardType.Password),

    /** The digits of an authenticator only: the first code of a set-up. */
    Totp(KeyboardType.NumberPassword),
}

/** The one field for an authentication code; its label is its accessible name (`AUTH-A3`). */
@Composable
internal fun CodeField(
    input: CodeInput,
    error: String?,
    kind: CodeKind,
    mode: FieldMode,
    modifier: Modifier = Modifier,
) {
    val autofill = LocalAutofillManager.current
    LaunchedEffect(mode) {
        // Sent: a code is not worth saving, so the autofill session ends with nothing asked.
        if (mode == FieldMode.Disabled) autofill?.cancel()
    }
    AppTextField(
        value = input.code.value,
        onValueChange = { typed ->
            val code = TypedCode(typed)
            input.onChange(if (kind == CodeKind.Totp) code.digits() else code)
        },
        label = stringResource(DesignR.string.mfa_code_label),
        modifier = modifier.fillMaxWidth(),
        options =
            TextFieldOptions(
                errorText = error,
                keyboardType = kind.keyboard,
                imeAction = ImeAction.Done,
                onImeAction = input.onSubmit,
                autofillType = OneTimeCode,
                mode = mode,
            ),
    )
}
