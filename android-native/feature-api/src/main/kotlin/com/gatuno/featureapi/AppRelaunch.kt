package com.gatuno.featureapi

/** What of the app the next process opens with. */
enum class Relaunch {
    /** The same screens with what was typed and scrolled, as after the system ended the process (#924). */
    SAME_PLACE,

    /** A new task at the start destination, for a change that leaves nothing to go back to (#573). */
    CLEAN_START,
}

/**
 * Ends the process of the app and opens it again. Only for a tap of the user: the system starts
 * nothing for an app in the background, which then only ends.
 */
fun interface AppRelaunch {
    fun relaunch(how: Relaunch)

    companion object {
        /** Where there is no app around a screen: a test or a preview. */
        val None = AppRelaunch {}
    }
}
