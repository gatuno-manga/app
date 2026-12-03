package fixtures

import kotlinx.coroutines.delay
import uniffi.gatuno.Book

class Poller {
    val books = mutableListOf<Book>()

    suspend fun poll() {
        delay(1000)
        while (true) { }
    }
}
