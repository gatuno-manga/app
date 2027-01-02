package com.gatuno.app

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Bundle
import androidx.core.content.edit
import java.util.UUID

private const val STATE = "com.gatuno.app.relaunch.STATE"
private const val PROOF = "com.gatuno.app.relaunch.PROOF"

private fun Context.proofs() = getSharedPreferences("relaunch", Context.MODE_PRIVATE)

/**
 * Starts [this] Activity anew in a cleared task and ends the process, both at once on the main
 * thread, as #553 proved for the server change. [state] is what the new one opens with, the saved
 * state of this one; without it the app starts clean.
 *
 * The Activity is exported, so any app can send it extras: the state is taken only with a proof
 * that is kept in private storage and used once.
 */
internal fun Activity.relaunch(
    state: Bundle?,
    end: () -> Unit = { Runtime.getRuntime().exit(0) },
) {
    val intent = Intent.makeRestartActivityTask(ComponentName(this, javaClass))
    if (state != null) {
        val proof = UUID.randomUUID().toString()
        proofs().edit(commit = true) { putString(PROOF, proof) }
        intent.putExtra(STATE, state).putExtra(PROOF, proof)
    }
    startActivity(intent)
    end()
}

/** The state [relaunch] carried to this Activity, the first time it is asked for. */
internal fun Activity.carriedState(): Bundle? {
    val proof = intent.getStringExtra(PROOF)
    if (proof == null || proof != proofs().getString(PROOF, null)) return null
    proofs().edit { remove(PROOF) }
    return intent.getBundleExtra(STATE)?.also { it.classLoader = javaClass.classLoader }
}
