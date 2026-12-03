package fixtures

import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull

class TimeoutViewModel {
    suspend fun load() {
        withTimeout(1000) { }
        withTimeoutOrNull(1000) { }
    }
}
