package fixtures

import kotlinx.coroutines.flow.MutableStateFlow
import uniffi.gatuno.Book

class ShelfViewModel {
    private val titles = MutableStateFlow<Book?>(null)
}
