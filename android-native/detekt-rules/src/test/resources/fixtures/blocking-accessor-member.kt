package fixtures

import com.gatuno.app.startup.CoreStart

class Blocking(private val start: CoreStart) {
    fun core(): Any = kotlinx.coroutines.runBlocking { start.awaitCore() }
}
