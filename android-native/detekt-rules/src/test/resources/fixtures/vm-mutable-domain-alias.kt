package fixtures

import uniffi.gatuno.Book as RustBook

class AliasViewModel {
    val books = mutableSetOf<RustBook>()
}
