package fixtures

import kotlinx.coroutines.runBlocking

interface Start {
    suspend fun awaitCore(): Any
}

class Blocking(private val start: Start) {
    fun core(): Any = runBlocking { start.awaitCore() }
}
