package fixtures

class ForwardViewModel(private val core: Core) {
    fun retry(id: String) {
        core.downloads.retry(id)
        core.downloads.retry()
    }
}

class Core {
    val downloads = Downloads()
}

class Downloads {
    fun retry(id: String = "") = Unit
}
