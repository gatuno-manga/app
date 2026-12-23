package com.gatuno.app.startup

import android.app.Activity
import android.view.View
import android.view.ViewTreeObserver

/**
 * Keeps the system splash on screen while [starting] answers true, by holding back the first
 * frame of the content. The splash is the only loading screen of the start (#388).
 */
internal fun Activity.keepSplashWhile(starting: () -> Boolean) {
    val content = findViewById<View>(android.R.id.content)
    content.viewTreeObserver.addOnPreDrawListener(
        object : ViewTreeObserver.OnPreDrawListener {
            override fun onPreDraw(): Boolean {
                if (starting()) return false
                content.viewTreeObserver.removeOnPreDrawListener(this)
                return true
            }
        },
    )
}
