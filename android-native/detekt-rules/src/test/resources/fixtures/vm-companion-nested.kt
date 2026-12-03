package fixtures

import kotlinx.coroutines.delay

class OuterViewModel {
    companion object {
        suspend fun wait() = delay(1)
    }
}
