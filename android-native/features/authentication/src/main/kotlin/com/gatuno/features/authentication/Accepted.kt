package com.gatuno.features.authentication

import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.featureapi.Navigator

/** Why the typed email and password are worth saving: the server said yes to them, or may have. */
enum class Acceptance {
    /** The user is signed in: the authentication screens close. */
    SignedIn,

    /** A second factor is asked for: the challenge opens. */
    MfaRequired,

    /** The account exists, and the sign-in after it failed: the screen stays and says so. */
    AccountCreated,

    /**
     * No answer came to the creation, and the user goes to sign in. A saved password of an account
     * that does not exist does no harm; a generated one that is lost locks the user out.
     */
    AccountMayExist,
}

/**
 * Leaves the screen as the acceptance asks, with the return target the screen was given: cases (b)
 * and (a) of #551. The shell decides what shows.
 */
internal fun Acceptance.leave(
    navigator: Navigator,
    returnTo: ReturnTarget?,
) = when (this) {
    Acceptance.SignedIn -> navigator.signedIn(returnTo)
    Acceptance.MfaRequired -> navigator.open(Destination.MfaChallenge(returnTo))
    Acceptance.AccountCreated -> Unit
    Acceptance.AccountMayExist -> navigator.open(Destination.SignIn(returnTo))
}

/** The acceptance the submit number [submit] got, for the screen to act on once. */
data class Accepted(
    val submit: Int,
    val what: Acceptance,
)

/**
 * Counts the submits of a form, so what the server accepted is acted on once per submit. The
 * object of #406 keeps an outcome until the next submit, and a rotation shows the state again.
 */
internal class SubmitCount {
    /** The number of the last submit; 0 before the first. */
    var last: Int = 0
        private set
    private var actedOn = 0

    /** A submit is sent: what comes from now on answers it. */
    fun sent() {
        last++
    }

    /** The screen acted on what the last submit got. */
    fun acted() {
        actedOn = last
    }

    /** [what] as news of the last submit, or null when there is none or it was acted on. */
    fun news(what: Acceptance?): Accepted? = what?.takeIf { actedOn < last }?.let { Accepted(last, it) }
}
