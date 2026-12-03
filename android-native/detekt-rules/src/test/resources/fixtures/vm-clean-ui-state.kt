package fixtures

import kotlinx.coroutines.flow.MutableStateFlow

data class BooksUiState(val loading: Boolean = true)

class UiStateViewModel {
    private val state = MutableStateFlow<BooksUiState>(BooksUiState())
}
