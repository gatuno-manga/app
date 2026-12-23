package com.gatuno.app

import android.content.ComponentName
import android.content.Context
import androidx.activity.ComponentActivity
import androidx.test.core.app.ApplicationProvider
import org.junit.rules.ExternalResource
import org.robolectric.Shadows.shadowOf

/**
 * Lets `createComposeRule` start its host Activity in this module. `ui-test-manifest` declares
 * that Activity, and a test dependency's manifest is not merged into an application module, so
 * the test declares it to Robolectric instead of shipping it in the debug build. It has to run
 * before the Compose rule: give it `order = 0` and the Compose rule `order = 1`.
 */
class ComposeHostRule : ExternalResource() {
    override fun before() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        shadowOf(context.packageManager).addActivityIfNotPresent(ComponentName(context, ComponentActivity::class.java))
    }
}
