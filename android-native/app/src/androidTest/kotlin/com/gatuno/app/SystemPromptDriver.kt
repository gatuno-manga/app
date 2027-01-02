package com.gatuno.app

import android.accessibilityservice.AccessibilityService
import android.app.Instrumentation
import android.content.ComponentName
import android.os.ParcelFileDescriptor
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.ACTION_CLICK
import com.gatuno.core.R as CoreR

/**
 * What the user does with the authentication sheet of the system, and with the screen lock behind
 * it. The sheet is a window of the system, so it is found among the windows on screen, which
 * needs the flag to read every window, and it is typed into through the shell.
 */
internal class SystemPromptDriver(
    private val instrumentation: Instrumentation,
) {
    private val automation = instrumentation.uiAutomation
    private val title = instrumentation.targetContext.getString(CoreR.string.device_prompt_reason)

    /** Whether a window on screen shows the reason of the app's prompt. */
    fun isShown(): Boolean =
        automation.windows.any { window ->
            window.root
                ?.findAccessibilityNodeInfosByText(title)
                .orEmpty()
                .isNotEmpty()
        }

    /**
     * Every window on screen, the front one first, for the message of a failure: a dialog of the
     * system over the app ("isn't responding") is named by its title (#677, #1017).
     */
    fun windowsOnScreen(): String =
        automation.windows
            .joinToString { window ->
                val owner = window.root?.packageName ?: "no readable content"
                "'${window.title}' ($owner${if (window.isActive) ", active" else ""})"
            }.ifEmpty { "none" }

    /** One Back: the first can close the keyboard of the sheet and leave the sheet open. */
    fun back() {
        automation.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)
    }

    /**
     * Types the PIN once the sheet has slid in. The system takes a right PIN that comes earlier
     * and then reports the sheet as dismissed by the user, not as an authentication.
     */
    fun enterPin() {
        Thread.sleep(SLIDE_IN_MS)
        shell("input text $PIN")
        shell("input keyevent KEYCODE_ENTER")
    }

    /**
     * Taps the button that reads [label], in any window, once it is there; it gives up after a while.
     * It walks the tree a screen reader has, because Compose answers no search by text.
     */
    fun tap(label: String) {
        val looks = generateSequence { Thread.sleep(LOOK_MS) }.take(LOOKS)
        check(looks.any { buttonThatReads(label)?.performAction(ACTION_CLICK) == true }) {
            "no button reads '$label'. Windows on screen, front first: ${windowsOnScreen()}"
        }
    }

    private fun buttonThatReads(label: String): AccessibilityNodeInfo? =
        automation.windows
            .asSequence()
            .mapNotNull { it.root }
            .flatMap(::nodesUnder)
            .filter { it.text?.toString() == label }
            .firstNotNullOfOrNull { node -> generateSequence(node) { it.parent }.find { it.isClickable } }

    private fun nodesUnder(node: AccessibilityNodeInfo): Sequence<AccessibilityNodeInfo> =
        sequenceOf(node) +
            (0 until node.childCount).asSequence().mapNotNull(node::getChild).flatMap(::nodesUnder)

    fun goHome() {
        automation.performGlobalAction(AccessibilityService.GLOBAL_ACTION_HOME)
    }

    /** What a tap on the icon of the app does: its task comes back as it was. */
    fun bringToFront(launcher: ComponentName) {
        val intent = "-a android.intent.action.MAIN -c android.intent.category.LAUNCHER"
        shell("am start -W $intent -n ${launcher.flattenToString()}")
    }

    /** The user removes the screen lock in the settings of the device. */
    fun removeScreenLock() = shell("locksettings clear --old $PIN")

    /** Runs [block] on a device with a screen lock, which is removed again whatever happens. */
    fun <T> withScreenLock(block: () -> T): T {
        shell("locksettings set-pin $PIN")
        try {
            return block()
        } finally {
            removeScreenLock()
        }
    }

    /** Runs [command] in the shell and waits until it ended. */
    private fun shell(command: String) {
        ParcelFileDescriptor.AutoCloseInputStream(automation.executeShellCommand(command)).use { it.readBytes() }
    }

    private companion object {
        const val PIN = "1234"
        const val LOOK_MS = 200L
        const val LOOKS = 100

        /** The system takes about 0.4 s; a busy machine takes longer. */
        const val SLIDE_IN_MS = 2_000L
    }
}
