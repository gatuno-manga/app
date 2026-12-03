package fixtures

class RetryViewModel(private val flow: Source) {
    fun load() {
        flow.retry(3)
        flow.retryWhen { _, _ -> true }
    }
}

class Source {
    fun retry(times: Int) = Unit
    fun retryWhen(block: (Int, Int) -> Boolean) = Unit
}
