package com.gatuno.app.trust

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test
import java.security.KeyStore
import java.security.cert.Certificate
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

/** Two public CA certificates of the JDK that runs the test. */
private fun certificates(): List<Certificate> {
    val factory = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
    factory.init(null as KeyStore?)
    return factory.trustManagers
        .filterIsInstance<X509TrustManager>()
        .first()
        .acceptedIssuers
        .take(2)
}

private fun store(vararg entries: Pair<String, Certificate>): KeyStore =
    KeyStore.getInstance(KeyStore.getDefaultType()).apply {
        load(null)
        entries.forEach { (alias, certificate) -> setCertificateEntry(alias, certificate) }
    }

class DeviceCasTest {
    private val first = certificates()[0]
    private val second = certificates()[1]

    @Test
    fun `another certificate under the name of a user CA is a change`() =
        assertNotEquals(casOf(store("user:0a.0" to first)), casOf(store("user:0a.0" to second)))

    @Test
    fun `the same certificates are no change`() =
        assertEquals(
            casOf(store("user:0a.0" to first, "system:1b.0" to second)),
            casOf(store("user:0a.0" to first, "system:1b.0" to second)),
        )

    @Test
    fun `a system CA that is switched off is a change`() {
        val both = casOf(store("system:0a.0" to first, "system:1b.0" to second))

        assertNotEquals(both, casOf(store("system:0a.0" to first)))
    }
}
