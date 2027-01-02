package com.gatuno.testing.fakes

import com.gatuno.core.ffi.AppLockGrace
import com.gatuno.core.ffi.AppLockPage
import com.gatuno.core.ffi.AppLockPageState
import com.gatuno.core.ffi.AppLockPageStateListener
import com.gatuno.core.ffi.DeviceCredential
import com.gatuno.core.ffi.DeviceScreenLock
import com.gatuno.core.ffi.LockChoices
import com.gatuno.core.ffi.LockMode
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.PromptOpen
import com.gatuno.core.ffi.Subscription

/** The state of an app lock page on a device with a screen lock, with the default values. */
fun appLockPage(
    lock: LockMode = LockMode.DISABLED,
    choices: LockChoices = LockChoices.KEPT,
): AppLockPageState =
    AppLockPageState(
        lock = lock,
        credential = DeviceCredential.ALLOWED,
        grace = AppLockGrace.ONE_MINUTE,
        screenLock = DeviceScreenLock.PRESENT,
        prompt = PromptOpen.NOT_SHOWING,
        choices = choices,
    )

/** An [AppLockPage] with no Rust object behind it, over a [FakeScreenObject] a test reads (#595). */
open class FakeAppLockPage(
    first: AppLockPageState = appLockPage(),
) : AppLockPage(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): AppLockPageState = script.state

    override fun subscribeState(listener: AppLockPageStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override suspend fun setLock(mode: LockMode) = script.command<Unit>("setLock", mode)

    override suspend fun setDeviceCredential(credential: DeviceCredential) =
        script.command<Unit>("setDeviceCredential", credential)

    override suspend fun setGrace(grace: AppLockGrace) = script.command<Unit>("setGrace", grace)

    override fun leave() = script.command<Unit>("leave")

    override fun toldChoices() = script.command<Unit>("toldChoices")

    override fun close() = script.close()
}
