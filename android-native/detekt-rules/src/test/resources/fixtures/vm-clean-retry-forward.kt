package fixtures

class ForwardViewModel(private val core: Core) {
    fun retry(id: String) {
        core.queue.retry(id)
        core.queue.retry()
    }
}

class Core {
    val queue = Queue()
}

class Queue {
    fun retry(id: String = "") = Unit
}
