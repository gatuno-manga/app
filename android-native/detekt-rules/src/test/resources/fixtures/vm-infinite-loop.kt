package fixtures

class LoopViewModel {
    fun poll() {
        while (true) {
            tick()
        }
    }

    private fun tick() = Unit
}
