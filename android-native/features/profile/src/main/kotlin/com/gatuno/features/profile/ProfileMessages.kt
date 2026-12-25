package com.gatuno.features.profile

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.ProfileUploadReason
import com.gatuno.designsystem.components.molecules.FormMessageKind

/** The message of a failed image (`USER-C11`). Exhaustive: a reason added in Rust needs its string here. */
@Composable
internal fun failureMessage(reason: ProfileUploadReason): String =
    when (reason) {
        ProfileUploadReason.UnsupportedType -> stringResource(R.string.profile_user_image_error_type)
        is ProfileUploadReason.TooLarge ->
            stringResource(R.string.profile_user_image_error_too_large, reason.limitMegabytes.toInt())
        ProfileUploadReason.Forbidden -> stringResource(R.string.profile_user_image_error_forbidden)
        ProfileUploadReason.Network -> stringResource(R.string.profile_user_image_error_network)
        ProfileUploadReason.Unknown -> stringResource(R.string.profile_user_image_error_unknown)
    }

internal fun ProfileUploadReason.messageKind(): FormMessageKind =
    if (this == ProfileUploadReason.Network) FormMessageKind.Unreachable else FormMessageKind.Error
