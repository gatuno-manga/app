package fixtures

import uniffi.gatuno.Book

class LocalViewModel {
    fun sorted(books: List<Book>): List<Book> {
        val copy = mutableListOf<Book>()
        copy.addAll(books)
        return copy
    }
}
