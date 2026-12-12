package fixtures

import kotlinx.coroutines.flow.MutableStateFlow

data class ShelfUiState(val loading: Boolean = true)

class UiStateViewModel {
    private val state = MutableStateFlow<ShelfUiState>(ShelfUiState())
}
