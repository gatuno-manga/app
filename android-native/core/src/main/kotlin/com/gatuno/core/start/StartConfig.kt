package com.gatuno.core.start

import android.content.Context
import android.provider.Settings
import com.gatuno.core.config.DeviceIdCandidate
import com.gatuno.core.config.StoragePaths
import com.gatuno.core.device.SystemBiometricPrompt
import com.gatuno.core.ffi.AppConfig
import com.gatuno.core.ffi.StartValues
import com.gatuno.core.secrets.KeystoreSecretStore
import java.io.File

/** The directory of the secret store's entries: beside the paths of [StoragePaths], in no wiped root. */
private const val SECRETS_DIRECTORY = "gatuno/secrets"

/**
 * The config record `Core` is built from: the paths under `Context.noBackupFilesDir`, the device
 * id candidate, the ports and the start values of `device`. It needs no Activity, so a Worker
 * can build `Core` first.
 *
 * [deviceStart] holds the values of this moment, which the accessor read right before: the
 * lifecycle is "foreground" when an Activity is already started, as it is when the Activity is
 * the one that asks for `Core`.
 *
 * The callbacks of the record (the secret store, the biometric prompt) never call [awaitCore]:
 * Rust calls them while `Core` is still being built, so the call would wait for itself.
 */
internal fun startConfig(
    context: Context,
    deviceStart: StartValues,
): AppConfig {
    val paths = StoragePaths.under(context.noBackupFilesDir)
    return AppConfig(
        bootstrapDir = paths.bootstrapDir,
        settingsFile = paths.settingsFile,
        storeDir = paths.storeDir,
        coverDir = paths.coverDir,
        pageCacheDir = paths.pageCacheDir,
        downloadDir = paths.downloadDir,
        logDir = paths.logDir,
        storeTrash = paths.storeTrash,
        coverTrash = paths.coverTrash,
        pageCacheTrash = paths.pageCacheTrash,
        downloadTrash = paths.downloadTrash,
        logTrash = paths.logTrash,
        deviceIdCandidate = DeviceIdCandidate.from(androidId(context)),
        secretStore = KeystoreSecretStore(secretsDirectory(context)),
        biometricPrompt = SystemBiometricPrompt(context),
        deviceStart = deviceStart,
    )
}

/**
 * Where the secret store keeps its entries: credential-encrypted storage that backup skips, so
 * they are readable after the first unlock while the device is locked (`AUTH-C11`).
 */
internal fun secretsDirectory(context: Context): File = File(context.noBackupFilesDir, SECRETS_DIRECTORY)

/** `ANDROID_ID`, or null where the platform gives none; the candidate is then random. */
private fun androidId(context: Context): String? =
    Settings.Secure.getString(context.contentResolver, Settings.Secure.ANDROID_ID)
