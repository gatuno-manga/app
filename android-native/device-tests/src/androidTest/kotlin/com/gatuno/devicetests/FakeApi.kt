package com.gatuno.devicetests

import java.io.BufferedReader
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.UUID
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import kotlin.concurrent.thread

/** A chapter the server has: its book, its place in it and how many page images it has. */
private data class ServedChapter(
    val book: String,
    val index: Int,
    val pages: Int,
)

/**
 * A server on the loopback of the device with the few answers a download needs, shaped like those
 * of `gatuno-manga/api` at `f130d7f8`: `GET /health/liveness`, `/books/:id`, `/books/:id/chapters`
 * and `/chapters/:id`, and the page images. The images can be held, so a run stays live for as
 * long as a test needs it to, and the server can go away and come back at its address while the
 * network stays ([stop], [start]).
 */
internal class FakeApi : AutoCloseable {
    @Volatile
    private var socket = listen(0)
    private val port = socket.localPort
    private val chapters = LinkedHashMap<String, ServedChapter>()
    private val requests = CopyOnWriteArrayList<String>()

    @Volatile
    private var gate = CountDownLatch(0)

    @Volatile
    private var away = false

    /** The address the app is set up with. */
    val url = "http://$LOOPBACK:$port"

    init {
        serve(socket)
    }

    private fun listen(port: Int) = ServerSocket(port, BACKLOG, InetAddress.getByName(LOOPBACK))

    private fun serve(socket: ServerSocket) {
        thread(isDaemon = true, name = "fake-api") {
            // The accept throws once the socket is closed, which is what ends the thread.
            runCatching { while (true) socket.accept().let { thread(isDaemon = true) { answer(it) } } }
        }
    }

    /** A new book of [chapterCount] chapters with [pages] images each; its id. */
    @Synchronized
    fun addBook(
        chapterCount: Int,
        pages: Int,
    ): String {
        val book = UUID.randomUUID().toString()
        repeat(chapterCount) { chapters[UUID.randomUUID().toString()] = ServedChapter(book, it + 1, pages) }
        return book
    }

    /** Every image asked for from now on waits for [release]. */
    fun hold() {
        gate = CountDownLatch(1)
    }

    fun release() = gate.countDown()

    /** The images of [book] that were asked for, each once however often it was. */
    @Synchronized
    fun imagesAskedOf(book: String): Set<String> {
        val own = chapters.filterValues { it.book == book }.keys
        return requests.filter { path -> path.startsWith("/images/") && path.split('/')[2] in own }.toSet()
    }

    /** The server goes away: it refuses every connection, and the requests it holds get no answer. */
    fun stop() {
        away = true
        socket.close()
        release()
    }

    /** The server is back at the same address. */
    fun start() {
        away = false
        socket = listen(port).also(::serve)
    }

    override fun close() {
        release()
        socket.close()
    }

    private fun answer(client: Socket) {
        // The app drops a connection when a run is stopped, and the write then fails.
        runCatching {
            client.use {
                val path = readPath(it.getInputStream().bufferedReader())
                requests += path
                if (path.startsWith("/images/")) gate.await()
                if (away) return
                val body = bodyOf(path)
                val status = if (body == null) "404 Not Found" else "200 OK"
                val bytes = (body ?: "{}").toByteArray()
                val type = if (path.startsWith("/images/")) "image/webp" else "application/json"
                val head =
                    "HTTP/1.1 $status\r\ncontent-type: $type\r\ncontent-length: ${bytes.size}\r\nconnection: close\r\n\r\n"
                it.getOutputStream().run {
                    write(head.toByteArray() + bytes)
                    flush()
                }
            }
        }
    }

    /** The path of the request without its query; the headers are read and dropped. */
    private fun readPath(reader: BufferedReader): String {
        val path = reader.readLine().split(' ')[1].substringBefore('?')
        while (reader.readLine().isNotEmpty()) Unit
        return path
    }

    @Synchronized
    private fun bodyOf(path: String): String? {
        val parts = path.trim('/').split('/')
        return when {
            path == "/health/liveness" -> """{"status":"ok","version":"1.18.1"}"""
            parts[0] == "books" && parts.size == 2 -> bookBody(parts[1])
            parts[0] == "books" && parts.last() == "chapters" -> chapterListBody(parts[1])
            parts[0] == "chapters" -> chapters[parts[1]]?.let { chapterBody(parts[1], it) }
            parts[0] == "images" -> "x".repeat(IMAGE_BYTES)
            else -> null
        }
    }

    private fun bookBody(id: String): String =
        """{"data":{"id":"$id","title":"A book","type":"manga","cover":null,"authors":[],"tags":[],""" +
            """"sensitiveContent":[]},"meta":null}"""

    private fun chapterListBody(book: String): String {
        val items =
            chapters.filterValues { it.book == book }.map { (id, chapter) -> "{${fieldsOf(id, chapter)}}" }
        return """{"data":$items,"nextCursor":null,"hasNextPage":false,"availableLanguages":["en"]}"""
    }

    private fun chapterBody(
        id: String,
        chapter: ServedChapter,
    ): String {
        val pages =
            List(chapter.pages) { """{"index":$it,"path":"$url/images/$id/$it.webp","metadata":null}""" }
        return """{"data":{${fieldsOf(id, chapter)},"bookId":"${chapter.book}","pages":$pages},"meta":null}"""
    }

    private fun fieldsOf(
        id: String,
        chapter: ServedChapter,
    ): String =
        """"id":"$id","title":"A chapter","index":${chapter.index},"languageCode":"en","contentType":"image",""" +
            """"scrapingStatus":"ready""""

    private companion object {
        /** Named, because the loopback address Android answers is the one of IPv6. */
        const val LOOPBACK = "127.0.0.1"
        const val BACKLOG = 50
        const val IMAGE_BYTES = 256
    }
}
