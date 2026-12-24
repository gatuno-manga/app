package com.gatuno.app.background

import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

/** `DOWN-C11`: the request is made once per process, and only when the permission is not granted. */
class NotificationPermissionAskTest {
    @Before
    fun newProcess() = NotificationPermissionAsk.reset()

    @Test
    fun it_asks_once_per_process_even_from_another_activity() {
        var requests = 0
        val first = NotificationPermissionAsk(isGranted = { false }, request = { requests += 1 })
        val recreated = NotificationPermissionAsk(isGranted = { false }, request = { requests += 1 })

        first.onQueueHasWork()
        first.onQueueHasWork()
        recreated.onQueueHasWork()

        assertEquals(1, requests)
    }

    @Test
    fun it_does_not_ask_when_the_permission_is_granted() {
        var requests = 0

        NotificationPermissionAsk(isGranted = { true }, request = { requests += 1 }).onQueueHasWork()

        assertEquals(0, requests)
    }
}
