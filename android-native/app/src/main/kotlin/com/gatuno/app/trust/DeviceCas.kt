package com.gatuno.app.trust

import java.security.KeyStore
import java.security.MessageDigest

private const val USER_ALIAS = "user:"

/**
 * The CA certificates Android holds now, as names to compare and nothing else: no trust is decided
 * from them. A system CA is its alias (the user can only switch it off, which takes the alias away);
 * a CA the user installed is its alias and a digest of the certificate, since another one with the
 * same subject takes the same alias.
 */
internal fun deviceCas(): Set<String> = casOf(KeyStore.getInstance("AndroidCAStore").apply { load(null) })

internal fun casOf(store: KeyStore): Set<String> =
    store
        .aliases()
        .toList()
        .map { alias ->
            val certificate = if (alias.startsWith(USER_ALIAS)) store.getCertificate(alias) else null
            if (certificate == null) alias else "$alias ${digestOf(certificate.encoded)}"
        }.toSet()

private fun digestOf(bytes: ByteArray): String =
    MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
