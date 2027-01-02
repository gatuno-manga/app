package com.gatuno.app.trust

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.addCallback

/** Should the process not end after all, the app comes back after this long. */
private const val GIVE_UP_MILLIS = 5_000L

/**
 * The empty window over the app for the moment before its process ends in front of the user (#924):
 * with it on top, the system saves the state of the Activity below and opens that one again in the
 * new process. It shows the background of the app and nothing else.
 */
internal class TrustRestartActivity :
    ComponentActivity(),
    ShowsNothing {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // A new process that was given it back has nothing to end.
        if (!asked) {
            finish()
            return
        }
        // Back would show the app again and keep the old process.
        onBackPressedDispatcher.addCallback(this) {}
        window.decorView.postDelayed(::finish, GIVE_UP_MILLIS)
    }

    companion object {
        /** Set by the process that is about to end, before it starts the Activity. */
        var asked = false
    }
}
