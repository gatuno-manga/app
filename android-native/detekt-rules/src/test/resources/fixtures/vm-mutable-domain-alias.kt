package fixtures

import uniffi.gatuno.Book as RustBook

class AliasViewModel {
    val titles = mutableSetOf<RustBook>()
}
