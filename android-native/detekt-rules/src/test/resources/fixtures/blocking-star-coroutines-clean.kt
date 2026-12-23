package fixtures

import kotlinx.coroutines.*

class Other(private val scope: CoroutineScope) {
    fun start() {
        scope.launch { delay(1) }
    }
}
