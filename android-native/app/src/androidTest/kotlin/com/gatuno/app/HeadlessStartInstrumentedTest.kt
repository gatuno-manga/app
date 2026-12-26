package com.gatuno.app

import android.accessibilityservice.AccessibilityServiceInfo
import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.view.ViewGroup
import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.compose.ui.node.RootForTest
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.core.view.children
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.work.ListenableWorker
import androidx.work.ListenableWorker.Result
import androidx.work.WorkerFactory
import androidx.work.WorkerParameters
import androidx.work.testing.TestListenableWorkerBuilder
import com.gatuno.app.background.CoreWorker
import com.gatuno.core.BuildConfig
import com.gatuno.core.device.ResumedActivityHolder
import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Device
import com.gatuno.core.ffi.UnlockException
import com.gatuno.core.start.CoreInit
import com.gatuno.core.start.awaitCore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import com.gatuno.features.applock.R as LockR

/** A Worker of the shell that keeps the `Core` it was given. */
internal class AskingWorker(
    context: Context,
    parameters: WorkerParameters,
) : CoreWorker(context, parameters) {
    override suspend fun doWork(core: Core): Result {
        given = core
        return Result.success()
    }

    companion object {
        @Volatile
        var given: Core? = null
    }
}

/**
 * The real library through the real accessor (#564): a Worker builds `Core` in a process with
 * no Activity, and the Activity that starts later gets that same `Core`. The shell supplies
 * its values to that `Core` although no Activity built it (#652): the lifecycle value follows
 * the Activity. The other order, an Activity that starts before `Core` is built, is
 * `DeviceValuesInstrumentedTest` of `:core`, which runs in a process of its own.
 *
 * It is also the start that shows a real authentication prompt (#430): the lock is turned on in the
 * process the Worker started, so the first Activity finds the app locked. That an unlock request
 * has a sheet then shows that the prompt port, which was built with no Activity, looks the
 * Activity up when it is called. From there it is the test of the lock cover (#431): what shows, when
 * the window is secure, a second lock, and the reset of a device that lost its screen lock.
 *
 * This is the one test of the module that starts the Activity or calls the accessor. Every
 * instrumented test of a module runs in one process and the accessor builds `Core` once per
 * process, so a second test that did either could run first and build `Core` from an Activity.
 *
 * It uses no Compose test rule. The rule drives composition from the test's own clock, so the
 * Activity's start would wait for the test while `ActivityScenario.launch` waits for the
 * Activity's first frame, which the splash gate holds until the start has answered: neither
 * moves. Without the rule the Activity runs as it does on a device, and the screen is read
 * from its semantics. Every wait here is bounded and says what it waited for.
 */
@RunWith(AndroidJUnit4::class)
class HeadlessStartInstrumentedTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context: Context = instrumentation.targetContext
    private val prompt = SystemPromptDriver(instrumentation)

    /** Built as WorkManager builds it, from a context and parameters, with no Activity. */
    private fun worker(): AskingWorker {
        val factory =
            object : WorkerFactory() {
                override fun createWorker(
                    appContext: Context,
                    workerClassName: String,
                    workerParameters: WorkerParameters,
                ): ListenableWorker = AskingWorker(appContext, workerParameters)
            }
        return TestListenableWorkerBuilder<AskingWorker>(context).setWorkerFactory(factory).build()
    }

    /**
     * [block] on another thread, failing with [waitingFor] when it takes longer than the bound.
     * The thread is interrupted then, and a [block] that polls with `Thread.sleep` ends on it;
     * `SystemClock.sleep` would swallow the interrupt and poll for ever. The failure names the
     * windows on screen, because one of another package in front can be the cause (#677).
     */
    private fun <T> bounded(
        waitingFor: String,
        block: () -> T,
    ): T {
        val executor = Executors.newSingleThreadExecutor()
        try {
            return executor.submit(block).get(WAIT_SECONDS, TimeUnit.SECONDS)
        } catch (_: TimeoutException) {
            throw AssertionError(
                "Gave up after $WAIT_SECONDS s waiting for $waitingFor. " +
                    "Windows on screen, front first: ${windowsOnScreen()}",
            )
        } finally {
            executor.shutdownNow()
        }
    }

    /**
     * The texts [activity] shows, read from the semantics of its own Compose views; empty while it
     * shows none. They are not read through the accessibility windows: the system can put a dialog
     * of its own in front ("Pixel Launcher isn't responding"), and it reports no window behind
     * that one, although the app is on screen (#677). Runs on the main thread.
     */
    private fun textsOf(activity: Activity): List<String> {
        val texts = mutableListOf<String>()
        val views = ArrayDeque(listOf(activity.window.decorView))
        while (views.isNotEmpty()) {
            val view = views.removeFirst()
            if (view is RootForTest) texts += textsUnder(view.semanticsOwner.unmergedRootSemanticsNode)
            if (view is ViewGroup) views += view.children
        }
        return texts
    }

    private fun textsUnder(node: SemanticsNode): List<String> =
        node.config
            .getOrNull(SemanticsProperties.Text)
            .orEmpty()
            .map { it.text } + node.children.flatMap(::textsUnder)

    /** Every window on screen, the front one first, for the message of a wait that gave up. */
    private fun windowsOnScreen(): String =
        instrumentation.uiAutomation.windows
            .joinToString { window ->
                val owner = window.root?.packageName ?: "no readable content"
                "'${window.title}' ($owner${if (window.isActive) ", active" else ""})"
            }.ifEmpty { "none" }

    /** The texts of the Activity once it shows any and [gone] is not among them, polled up to the bound. */
    private fun ActivityScenario<MainActivity>.textsWithout(gone: String): List<String> =
        bounded("the Activity to show a text, and '$gone' no more") {
            var texts = emptyList<String>()
            onActivity { texts = textsOf(it) }
            while (texts.isEmpty() || gone in texts) {
                Thread.sleep(POLL_MS)
                onActivity { texts = textsOf(it) }
            }
            texts
        }

    /** [android.app.UiAutomation.getWindows] is empty without the flag. */
    @Before
    fun readEveryWindow() {
        val automation = instrumentation.uiAutomation
        automation.serviceInfo =
            automation.serviceInfo.apply { flags = flags or AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS }
    }

    @Test
    fun aWorkerBuildsCoreWithNoActivityAndTheActivityThatStartsLaterGetsTheSameCoreAndThePrompt() {
        assertNull("an Activity is resumed before the Worker ran", ResumedActivityHolder.current())

        val result = bounded("the Worker to build Core") { runBlocking { worker().doWork() } }

        assertEquals(Result.success(), result)
        val fromWorker = requireNotNull(AskingWorker.given) { "the Worker was given no Core" }
        assertEquals(BuildConfig.RUST_CORE_VERSION, fromWorker.version())
        // The lifecycle value is read through a probe of the debug build.
        assertEquals("no Activity has started", AppState.BACKGROUND, fromWorker.device().probeLifecycle().state)

        prompt.withScreenLock {
            fromWorker.preferences().probeTurnLockOn()
            // The launch returns once the first frame is drawn, which the splash gate allows only
            // after the accessor answered the Activity.
            bounded("the Activity to draw its first frame (the splash gate never opened)") {
                ActivityScenario.launch(MainActivity::class.java)
            }.use { scenario ->
                theActivityHasTheCoreOfTheWorker(scenario, fromWorker)
                theCoverIsAllThatShows(scenario)
                anUnlockRequestShowsThePrompt(fromWorker)
                theAppIsShown(scenario)
                assertTrue("the window is open while the lock is on", scenario.isSecure())
                aReturnLocksTheAppAgain(scenario, fromWorker)
                aDeviceWithNoScreenLockOffersTheReset(scenario, fromWorker)
            }
        }
        assertNull(ResumedActivityHolder.current())
        awaitBackground(fromWorker.device())
    }

    private fun theActivityHasTheCoreOfTheWorker(
        scenario: ActivityScenario<MainActivity>,
        fromWorker: Core,
    ) {
        var activity: Activity? = null
        var held: Activity? = null
        scenario.onActivity {
            activity = it
            held = ResumedActivityHolder.current()
        }
        assertSame(activity, held)
        assertEquals("the Activity is started", AppState.FOREGROUND, fromWorker.device().probeLifecycle().state)

        val fromActivity = bounded("the accessor to answer") { runBlocking { awaitCore(requireNotNull(activity)) } }
        assertSame(fromWorker, (fromActivity as CoreInit.Ready).core)
    }

    /** The lock cover (#431): its texts and none of the app, in a window that is secure. */
    private fun theCoverIsAllThatShows(scenario: ActivityScenario<MainActivity>) {
        val cover = CoverTexts(context)
        val texts = scenario.textsWith(cover.title)
        assertEquals("something shows beside the cover", emptyList<String>(), texts - cover.all)
        assertTrue("the window is not secure under the cover", scenario.isSecure())
    }

    private fun ActivityScenario<MainActivity>.isSecure(): Boolean {
        var flags = 0
        onActivity { flags = it.window.attributes.flags }
        return flags and FLAG_SECURE != 0
    }

    /** The texts of the Activity once [wanted] is among them, polled up to the bound. */
    private fun ActivityScenario<MainActivity>.textsWith(wanted: String): List<String> =
        bounded("the text '$wanted'") {
            var texts = emptyList<String>()
            while (wanted !in texts) {
                Thread.sleep(POLL_MS)
                onActivity { texts = textsOf(it) }
            }
            texts
        }

    /** The lock of the probe has no grace period: leaving and coming back locks, and asks once. */
    private fun aReturnLocksTheAppAgain(
        scenario: ActivityScenario<MainActivity>,
        core: Core,
    ) {
        prompt.goHome()
        awaitBackground(core.device())
        prompt.bringToFront(ComponentName(context, MainActivity::class.java))
        awaitPrompt()
        theCoverIsAllThatShows(scenario)
        closePrompt()
        scenario.textsWith(CoverTexts(context).cancelled)
        // Neither the lock state nor the cover asks again by itself.
        Thread.sleep(QUIET_MS)
        assertFalse("a prompt the user closed came back", prompt.isShown())
    }

    /** With the screen lock gone the prompt cannot run: the cover offers the reset, which ends the lock. */
    private fun aDeviceWithNoScreenLockOffersTheReset(
        scenario: ActivityScenario<MainActivity>,
        core: Core,
    ) {
        val cover = CoverTexts(context)
        assertFalse("the reset is offered while the prompt can run", cover.reset in scenario.textsWith(cover.title))
        prompt.removeScreenLock()
        val refused = bounded("the request to end with no prompt") { runBlocking { unlocking(core).await() } }
        assertTrue("no screen lock ended as $refused", refused.exceptionOrNull() is UnlockException.NoScreenLock)
        // The request was not the cover's, so the cover asks for the reason itself.
        assertTrue("the reset is not offered", cover.reset in scenario.textsWith(cover.noScreenLock))

        prompt.tap(cover.reset)
        prompt.tap(cover.confirm)

        bounded("the window to be open again") { while (scenario.isSecure()) Thread.sleep(POLL_MS) }
        theAppIsShown(scenario)
    }

    /** The texts of the lock cover, as the app shows them. */
    private class CoverTexts(
        context: Context,
    ) {
        val title = context.getString(LockR.string.app_lock_app_lock_locked_title)
        val cancelled = context.getString(LockR.string.app_lock_app_lock_error_cancelled)
        val noScreenLock = context.getString(LockR.string.app_lock_app_lock_error_no_credentials)
        val reset = context.getString(LockR.string.app_lock_cover_reset)
        val confirm = context.getString(LockR.string.app_lock_cover_reset_confirm)
        val all =
            setOf(
                title,
                cancelled,
                context.getString(LockR.string.app_lock_app_lock_locked_desc),
                context.getString(LockR.string.app_lock_app_lock_unlock_button),
                context.getString(LockR.string.app_lock_app_lock_retry_button),
            )
    }

    private fun closePrompt() =
        bounded("Back to end the prompt") {
            while (prompt.isShown()) {
                prompt.back()
                Thread.sleep(BACK_MS)
            }
        }

    /**
     * The app is locked, so the first foreground opened a prompt on its own, and a request made
     * now shares it. A request after that one ended has a prompt of its own.
     */
    private fun anUnlockRequestShowsThePrompt(core: Core) {
        awaitPrompt()
        val shared = unlocking(core)
        closePrompt()
        val refused = bounded("the request to end with the prompt") { runBlocking { shared.await() } }
        assertTrue("a dismissed prompt ended as $refused", refused.exceptionOrNull() is UnlockException.Cancelled)

        val request = unlocking(core)
        awaitPrompt()
        assertFalse("the request ended before the user answered", request.isCompleted)
        prompt.enterPin()
        val passed = bounded("the PIN to unlock the app") { runBlocking { request.await() } }
        assertTrue("the right PIN ended as $passed", passed.isSuccess)
    }

    private fun unlocking(core: Core): Deferred<kotlin.Result<Unit>> =
        CoroutineScope(Dispatchers.IO).async { runCatching { core.app().unlock() } }

    private fun awaitPrompt() =
        bounded("the authentication sheet of the system") { while (!prompt.isShown()) Thread.sleep(POLL_MS) }

    /** The Activity went on to the app: the cover is gone, and it is not on the init-error screen. */
    private fun theAppIsShown(scenario: ActivityScenario<MainActivity>) {
        val texts = scenario.textsWithout(CoverTexts(context).title)
        assertFalse(
            "the init-error screen is shown: $texts",
            context.getString(R.string.app_init_error_title) in texts,
        )
    }

    /**
     * Waits, up to the bound, for the lifecycle value to be "background". The scenario is
     * closed, so the Activity has stopped. The value can still say "foreground" for a moment:
     * to close, the scenario starts an empty Activity of its own in this process, which counts
     * as any started Activity does, and finishes it without waiting.
     */
    private fun awaitBackground(device: Device) =
        bounded("the lifecycle value to be background after the Activity stopped") {
            while (device.probeLifecycle().state != AppState.BACKGROUND) Thread.sleep(POLL_MS)
        }

    private companion object {
        /** The bound of every wait of this test. */
        const val WAIT_SECONDS = 120L
        const val POLL_MS = 100L

        /** Between two presses of Back, so that the first has done its work. */
        const val BACK_MS = 500L

        /** How long no prompt may show after the user closed one. */
        const val QUIET_MS = 3_000L
    }
}
