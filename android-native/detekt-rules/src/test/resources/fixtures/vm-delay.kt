package fixtures

import kotlinx.coroutines.delay

class PollViewModel {
    suspend fun poll() {
        run { delay(1000) }
    }
}
