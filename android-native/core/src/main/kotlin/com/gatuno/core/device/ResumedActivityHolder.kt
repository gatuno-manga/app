package com.gatuno.core.device

import android.app.Activity
import android.app.Application
import android.os.Bundle
import java.lang.ref.WeakReference

/**
 * The one holder of the resumed Activity, registered by the application class.
 *
 * `Core` can be built first by a Worker, with no Activity, so a port implementation never keeps
 * an Activity: it asks [current] at call time and answers "no UI" when it is null. The holder
 * keeps the Activity weakly and drops it on pause and on destroy.
 */
object ResumedActivityHolder : Application.ActivityLifecycleCallbacks {
    private var resumed: WeakReference<Activity>? = null
    private var registered = false

    /** Starts tracking. Safe to call again: it registers once. */
    @Synchronized
    fun register(application: Application) {
        if (registered) return
        application.registerActivityLifecycleCallbacks(this)
        registered = true
    }

    /** The Activity that is resumed right now, or null when there is none. */
    @Synchronized
    fun current(): Activity? = resumed?.get()

    @Synchronized
    override fun onActivityResumed(activity: Activity) {
        resumed = WeakReference(activity)
    }

    @Synchronized
    override fun onActivityPaused(activity: Activity) = forget(activity)

    @Synchronized
    override fun onActivityDestroyed(activity: Activity) = forget(activity)

    private fun forget(activity: Activity) {
        if (resumed?.get() === activity) resumed = null
    }

    override fun onActivityCreated(
        activity: Activity,
        savedInstanceState: Bundle?,
    ) = Unit

    override fun onActivityStarted(activity: Activity) = Unit

    override fun onActivityStopped(activity: Activity) = Unit

    override fun onActivitySaveInstanceState(
        activity: Activity,
        outState: Bundle,
    ) = Unit
}
