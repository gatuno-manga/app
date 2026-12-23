package com.gatuno.core

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.IOException
import java.net.InetAddress
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.util.concurrent.atomic.AtomicInteger
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLServerSocket
import javax.net.ssl.SSLSocket
import javax.security.auth.x500.X500Principal
import kotlin.concurrent.thread

private const val KEYSTORE = "AndroidKeyStore"
private const val ALIAS = "gatuno-test-untrusted-tls"

/**
 * An HTTPS server on the loopback address whose certificate nothing trusts: self-signed, made
 * by the Android Keystore when the server starts and deleted when it closes.
 */
class UntrustedTlsServer : AutoCloseable {
    private val socket = serverSocket()
    private val accepted = AtomicInteger()

    val url = "https://127.0.0.1:${socket.localPort}/"

    /** How many connections reached the server. */
    val connections: Int get() = accepted.get()

    init {
        thread(isDaemon = true) {
            while (!socket.isClosed) serveOne()
        }
    }

    private fun serveOne() {
        try {
            (socket.accept() as SSLSocket).use { client ->
                accepted.incrementAndGet()
                client.startHandshake()
                client.outputStream.write("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".toByteArray())
            }
        } catch (_: IOException) {
            // The client refuses the certificate, or the server closed.
        }
    }

    override fun close() {
        socket.close()
        KeyStore.getInstance(KEYSTORE).apply { load(null) }.deleteEntry(ALIAS)
    }

    private fun serverSocket(): SSLServerSocket {
        generateCertificate()
        val keys = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        val managers = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm())
        managers.init(keys, null)
        val context = SSLContext.getInstance("TLS")
        context.init(managers.keyManagers, null, null)
        val loopback = InetAddress.getByName("127.0.0.1")
        return context.serverSocketFactory.createServerSocket(0, 1, loopback) as SSLServerSocket
    }

    private fun generateCertificate() {
        val spec =
            KeyGenParameterSpec
                .Builder(ALIAS, KeyProperties.PURPOSE_SIGN)
                .setDigests(
                    KeyProperties.DIGEST_NONE,
                    KeyProperties.DIGEST_SHA256,
                    KeyProperties.DIGEST_SHA384,
                    KeyProperties.DIGEST_SHA512,
                ).setCertificateSubject(X500Principal("CN=127.0.0.1"))
                .build()
        KeyPairGenerator
            .getInstance(KeyProperties.KEY_ALGORITHM_EC, KEYSTORE)
            .apply { initialize(spec) }
            .generateKeyPair()
    }
}
