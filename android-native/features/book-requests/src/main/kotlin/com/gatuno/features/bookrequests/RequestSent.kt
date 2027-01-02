package com.gatuno.features.bookrequests

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/**
 * Whether a request was sent and no list said so yet. The form sets it before it goes back, and the
 * list it goes back to shows it (`REQ-C7`): the form is gone by then, so it cannot.
 */
@Stable
internal class RequestSent {
    var isNews: Boolean by mutableStateOf(false)
        private set

    fun tell() {
        isNews = true
    }

    fun told() {
        isNews = false
    }
}
