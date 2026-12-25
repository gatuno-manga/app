package com.gatuno.featureapi

import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReturnTarget

/**
 * What a screen uses to move the app (#551, #398). It is the only way a screen navigates: no
 * screen holds the back stack. The host implements it and applies what the app crate answers.
 */
interface Navigator {
    /**
     * Forward navigation to another screen (case (a) of #551). The host asks the app crate and
     * pushes the destination it answers, which is not always [destination]: a guest who asks for
     * a signed-in-only destination gets sign-in with a return target. While the page shown holds
     * ([HoldPage]), what would cover or replace it is not shown.
     */
    fun open(destination: Destination)

    /**
     * A sign-in, sign-up or MFA challenge screen succeeded (case (b) of #551), with its return
     * target or none. The host removes the authentication screens and shows what the app crate
     * answers.
     */
    fun signedIn(returnTo: ReturnTarget?)

    /**
     * Back, as the system back gesture does: pops the stack shown, or does nothing at its root or on
     * a page that holds.
     */
    fun back()

    companion object {
        /** What a screen gets where there is no host: every call does nothing. */
        val None: Navigator =
            object : Navigator {
                override fun open(destination: Destination) = Unit

                override fun signedIn(returnTo: ReturnTarget?) = Unit

                override fun back() = Unit
            }
    }
}
