package fixtures

import uniffi.gatuno.Book

class LocalViewModel {
    fun sorted(titles: List<Book>): List<Book> {
        val copy = mutableListOf<Book>()
        copy.addAll(titles)
        return copy
    }
}
