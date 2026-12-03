package fixtures

class LookalikeViewModel(private val clock: Clock) {
    fun tick() {
        clock.timer()
    }
}

class Clock {
    fun timer() = Unit
}
