package com.gatuno.app.trust

import android.app.Activity

/** The process whose trust [CaChangeRestart] watches, as it acts on it. */
internal interface TrustingProcess {
    /** The CAs of the device now, as [deviceCas] names them. Slow: not for the main thread. */
    fun cas(): Set<String>

    /** The time, for how long ago something was; it goes on while the device sleeps. */
    fun now(): Long

    /** False while work runs that is not to be cut off. */
    val idle: Boolean

    /** Returns once [idle] and everything held in memory alone is saved. */
    suspend fun settle()

    /** False while the process must not end: a server change runs, or it ended too often. */
    suspend fun mayEnd(): Boolean

    /** Puts an empty Activity over [front], so that the system saves the state of that one. */
    fun cover(front: Activity)

    /** Leaves the system what is to go on in the next process. */
    suspend fun beforeEnd()

    /** Ends this process. */
    fun end()
}

/** An Activity that shows nothing of the app: it does not count as the app being seen. */
internal interface ShowsNothing
