package com.gatuno.app.startup

import android.app.ActivityManager
import android.content.Context

/** What became of "clear app data". */
internal enum class ClearOutcome {
    /** The system accepted the request; it ends the process once the data is gone. */
    Accepted,

    /** The system refused, and nothing was deleted. */
    Refused,
}

/** Deletes everything the app stored. A screen test replaces it with a fake. */
internal fun interface AppDataCleaner {
    fun clear(): ClearOutcome
}

/**
 * Asks the system to clear the app's data, as "Clear storage" of the system settings does: the
 * files (downloads, the store with the progress that was not synced, the settings, the secrets)
 * and the Keystore keys. It works with no `Core`, which is the state the init-error screen is in.
 */
internal class SystemAppDataCleaner(
    private val context: Context,
) : AppDataCleaner {
    override fun clear(): ClearOutcome {
        val accepted = context.getSystemService(ActivityManager::class.java).clearApplicationUserData()
        return if (accepted) ClearOutcome.Accepted else ClearOutcome.Refused
    }
}
