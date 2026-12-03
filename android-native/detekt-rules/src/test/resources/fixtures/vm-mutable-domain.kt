package fixtures

import kotlinx.coroutines.flow.MutableStateFlow
import uniffi.gatuno.Book

class BooksViewModel {
    private val books = MutableStateFlow<Book?>(null)
}
