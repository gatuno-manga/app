package com.gatuno.designsystem.components.molecules

/** What the end of a paged list shows. */
sealed interface LoadMoreState {
    /** The next page is being fetched. */
    data object Loading : LoadMoreState

    /** The next page failed: [message] says so and [onRetry] tries again. */
    data class Failed(
        val message: String,
        val onRetry: () -> Unit,
    ) : LoadMoreState
}
