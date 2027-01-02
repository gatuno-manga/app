package com.gatuno.designsystem.setting

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import com.gatuno.core.ffi.PreferencesException
import com.gatuno.core.ffi.SettingsWriteException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** A write that was not stored: the setting it was for, and which write of that setting it was. */
data class FailedSetting(
    val setting: Any,
    val write: Int,
)

/**
 * The writes of one screen, and the failure it has to tell. The state of the core changes only when a
 * value is stored, so after a failure the screen shows the value before and has only to say so.
 *
 * Only the last write of a setting counts: when an earlier one fails, what the person chose last is
 * still to come. A new try takes back the message of the one before. Used on the main thread.
 */
class SettingWrites {
    private val writes = mutableMapOf<Any, Int>()
    private val untold = MutableStateFlow<FailedSetting?>(null)

    val failure: StateFlow<FailedSetting?> = untold.asStateFlow()

    /** Runs [write], one of [setting]. Writes of different settings do not touch each other. */
    suspend fun run(
        setting: Any,
        write: suspend () -> Unit,
    ) {
        val number = (writes[setting] ?: 0) + 1
        writes[setting] = number
        if (untold.value?.setting == setting) untold.value = null
        if (!stored(write) && writes[setting] == number) untold.value = FailedSetting(setting, number)
    }

    /** Whether [write] stored its value, by the settings object or the preferences of the core. */
    private suspend fun stored(write: suspend () -> Unit): Boolean =
        try {
            write()
            true
        } catch (_: SettingsWriteException) {
            false
        } catch (_: PreferencesException) {
            false
        }

    /** The person was told of [failure]. */
    fun told(failure: FailedSetting) {
        untold.compareAndSet(failure, null)
    }
}

/**
 * Says [message] in [notices] when a write failed. One cut short by a rotation, or by going to a page
 * and back, is said again.
 */
@Composable
fun FailedWrite(
    writes: SettingWrites,
    message: String,
    notices: SnackbarHostState,
) {
    val failure by writes.failure.collectAsState()
    LaunchedEffect(failure, notices) {
        failure?.let {
            notices.showSnackbar(message)
            writes.told(it)
        }
    }
}
