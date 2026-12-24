package com.gatuno.app.background

import java.util.concurrent.atomic.AtomicBoolean

/**
 * `DOWN-C11`: the first time in a process that "queue has work" is true while an Activity is in
 * the foreground, the shell asks for the notification permission if it is not granted. It does
 * not ask again in that process, and a denial changes nothing else: downloads run, the Worker and
 * the service start, no notification is posted and no error is shown.
 *
 * The one flag is process-wide, so a second Activity or a recreated one does not ask again.
 */
internal class NotificationPermissionAsk(
    private val isGranted: () -> Boolean,
    private val request: () -> Unit,
) {
    /** Called when "queue has work" is true while an Activity is in the foreground. */
    fun onQueueHasWork() {
        if (asked.compareAndSet(false, true) && !isGranted()) request()
    }

    internal companion object {
        private val asked = AtomicBoolean(false)

        /** Forgets that the process asked; for a test that stands for a new process. */
        fun reset() = asked.set(false)
    }
}
