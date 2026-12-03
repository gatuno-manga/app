package fixtures

class DoLoopViewModel {
    fun poll() {
        do {
            tick()
        } while (true)
    }

    private fun tick() = Unit
}
