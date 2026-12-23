package com.gatuno.app.startup

import androidx.annotation.StringRes
import com.gatuno.app.R
import com.gatuno.core.ffi.InitException
import com.gatuno.core.ffi.RecoveryError

/**
 * The string of each cause of a failed init. Both `when`s are exhaustive, so a cause added to
 * the core does not compile until it has a string here. The cause's name is never shown.
 */
@StringRes
internal fun InitException.messageRes(): Int =
    when (this) {
        is InitException.RecoveryFailed -> reason.messageRes()
        is InitException.BootstrapUnreadable -> R.string.app_init_error_bootstrap_unreadable
        is InitException.StorageUnavailable -> R.string.app_init_error_storage_unavailable
        is InitException.MigrationFailed -> R.string.app_init_error_migration_failed
        is InitException.SecretStoreUnavailable -> R.string.app_init_error_secret_store_unavailable
        is InitException.NetworkUnavailable -> R.string.app_init_error_network_unavailable
    }

@StringRes
private fun RecoveryError.messageRes(): Int =
    when (this) {
        RecoveryError.STORAGE_FULL -> R.string.app_init_error_recovery_storage_full
        RecoveryError.INPUT_OUTPUT -> R.string.app_init_error_recovery_input_output
        RecoveryError.SECRET_STORE_UNAVAILABLE -> R.string.app_init_error_recovery_secret_store
    }
