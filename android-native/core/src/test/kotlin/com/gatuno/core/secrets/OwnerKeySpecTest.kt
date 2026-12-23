package com.gatuno.core.secrets

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.SecretOwner
import com.gatuno.core.start.secretsDirectory
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File

/**
 * `AUTH-C11`: the token is readable while the device is locked, for a background Worker. No test
 * locks a device, so this pins what decides it: the specification every owner's key is made from,
 * and the directory of the entries. The instrumented test reads the same from the real Keystore.
 */
@RunWith(RobolectricTestRunner::class)
class OwnerKeySpecTest {
    private fun eachSpec(check: (KeyGenParameterSpec) -> Unit) = SecretOwner.entries.forEach { check(ownerKeySpec(it)) }

    @Test
    fun noKeyAsksForTheUser() =
        eachSpec { spec ->
            assertFalse(spec.isUserAuthenticationRequired)
            assertFalse(spec.isUnlockedDeviceRequired)
            assertFalse(spec.isUserPresenceRequired)
            assertFalse(spec.isUserConfirmationRequired)
        }

    @Test
    fun noKeyStopsWorkingWithTimeOrUse() =
        eachSpec { spec ->
            assertNull(spec.keyValidityStart)
            assertNull(spec.keyValidityForOriginationEnd)
            assertNull(spec.keyValidityForConsumptionEnd)
            assertEquals(KeyProperties.UNRESTRICTED_USAGE_COUNT, spec.maxUsageCount)
        }

    @Test
    fun everyKeyIsAes256ForGcmUnderTheOwnersAlias() {
        assertEquals(
            listOf("gatuno.secret.session", "gatuno.secret.preferences"),
            SecretOwner.entries.map { ownerKeySpec(it).keystoreAlias },
        )
        eachSpec { spec ->
            assertEquals(KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT, spec.purposes)
            assertArrayEquals(arrayOf(KeyProperties.BLOCK_MODE_GCM), spec.blockModes)
            assertArrayEquals(arrayOf(KeyProperties.ENCRYPTION_PADDING_NONE), spec.encryptionPaddings)
            assertEquals(256, spec.keySize)
        }
    }

    @Test
    fun theEntriesAreUnderTheDirectoryThatBackupSkips() {
        val context = ApplicationProvider.getApplicationContext<android.content.Context>()
        assertFalse(context.isDeviceProtectedStorage)
        assertEquals(File(context.noBackupFilesDir, "gatuno/secrets"), secretsDirectory(context))
    }
}
