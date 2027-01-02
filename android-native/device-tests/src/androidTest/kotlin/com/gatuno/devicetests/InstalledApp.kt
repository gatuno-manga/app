package com.gatuno.devicetests

import android.accessibilityservice.AccessibilityServiceInfo
import android.app.Instrumentation
import android.content.ComponentName
import android.content.Context
import android.os.ParcelFileDescriptor.AutoCloseInputStream
import android.view.accessibility.AccessibilityNodeInfo

internal const val APP = "com.gatuno.app.next"
internal const val DOWNLOADS_SERVICE = "com.gatuno.app.background.DownloadsForegroundService"
internal const val WORKER_SERVICE = "androidx.work.impl.foreground.SystemForegroundService"

/** A notification of the app the system shows now. */
internal data class Shown(
    val title: String,
    val text: String?,
)

/** A service of the app that is in the foreground now, and its type as the system holds it. */
internal data class InForeground(
    val service: String,
    val type: Int,
)

/** The installed app as the device sees it: driven with shell commands and read from what the system reports. */
internal class InstalledApp(
    private val instrumentation: Instrumentation,
) {
    val context: Context = instrumentation.context
    private val resources = context.createPackageContext(APP, 0).resources
    private val automation = instrumentation.uiAutomation

    init {
        automation.serviceInfo =
            automation.serviceInfo.apply { flags = flags or AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS }
    }

    /** Runs [command] as the shell user and returns what it printed. No pipes and no quotes. */
    fun shell(command: String): String =
        AutoCloseInputStream(automation.executeShellCommand(command)).use { it.readBytes().decodeToString() }

    /**
     * As after an install: no data, no process, no permission asked or granted. But the system takes
     * it for an app in use, as after its user opened it: it runs no job of an app nobody opened yet, so
     * no work of a closed app would start (#852).
     */
    fun clear() {
        shell("input keyevent HOME")
        shell("run-as $APP pm default-state --user 0 $APP/$DOWNLOADS_SERVICE")
        shell("pm clear $APP")
        shell("pm clear-permission-flags $APP $POST_NOTIFICATIONS user-set user-fixed")
        shell("am set-standby-bucket $APP active")
    }

    /** Takes [service] out of the app until the next [clear]; only the app itself may, not the shell. */
    fun disable(service: String) = shell("run-as $APP pm disable --user 0 $APP/$service")

    fun allowNotifications() = shell("pm grant $APP $POST_NOTIFICATIONS")

    fun open() = shell("am start -W -n $APP/com.gatuno.app.MainActivity")

    /** Leaves the app and removes it from the recent apps. */
    fun closeTask() {
        shell("input keyevent HOME")
        val task = Regex("taskId=(\\d+): $APP/").find(shell("am stack list"))?.groupValues?.get(1)
        shell("am stack remove ${requireNotNull(task) { "the app has no task" }}")
    }

    /**
     * Asks the system to run the works of the app whose constraints and delay are all met now.
     *
     * A job whose delay is over can still be held for it: the system notices with an alarm, which
     * may come minutes late, and `run -s` refuses the job until then (#1007). Such a job is run
     * without `-s`, which passes over the delay and never over a network it waits for.
     */
    fun runDueWorks() {
        val header = Regex("JOB $WORK_NAMESPACE:u0a\\d+/(\\d+): ")
        val dump = shell("dumpsys jobscheduler $APP")
        val jobs = header.findAll(dump).toList()
        val ends = jobs.drop(1).map { it.range.first } + dump.length
        for ((job, end) in jobs.zip(ends)) {
            val onlyIfMet = if (isOverdue(dump.substring(job.range.first, end))) "" else "-s"
            shell("cmd jobscheduler run $onlyIfMet -n $WORK_NAMESPACE $APP ${job.groupValues[1]}")
        }
    }

    /** True for a job that waits for nothing but its delay, although that is over. */
    private fun isOverdue(job: String): Boolean =
        Regex("Unsatisfied constraints: TIMING_DELAY \\[").containsMatchIn(job) &&
            Regex("Run time: earliest=(-|0,)").containsMatchIn(job)

    /**
     * The jobs of the app as the system holds them, then its works as WorkManager does, each with its
     * job: for a failure, since the second starts the process of the app and changes what it asks about.
     */
    fun worksNow(): String {
        val jobs = shell("dumpsys jobscheduler $APP")
        val mark = mark()
        shell("am broadcast -a androidx.work.diagnostics.REQUEST_DIAGNOSTICS -p $APP")
        Thread.sleep(DIAGNOSTICS_MILLIS)
        return "$jobs\n${shell("logcat -d -T $mark -s WM-DiagnosticsWrkr")}"
    }

    /** The process, or null while there is none. */
    fun pid(): String? = shell("pidof $APP").trim().ifEmpty { null }

    /** Kills the process as the system does for memory: nothing of the app runs, its notification stays. */
    fun killProcess() = shell("run-as $APP kill -9 ${requireNotNull(pid()) { "no process to kill" }}")

    /** Runs [command] in the data of the app, as the app; paths are relative to its data directory. */
    fun runInData(command: String) = shell("run-as $APP $command")

    /**
     * Hands `DownloadsProbe` of the debug build its [extras] and returns what it answered; fails when
     * it did not carry them out.
     */
    fun probe(vararg extras: Pair<String, String>): String {
        val given = extras.joinToString(" ") { (name, value) -> "--es $name $value" }
        // The flag reaches an app that has not run since it was installed or cleared.
        val answer = shell("am broadcast -f 0x20 -n $APP/com.gatuno.app.probe.DownloadsProbe $given")
        check("result=-1" in answer) { "the probe failed: $answer" }
        return answer.substringAfter("data=\"", "").substringBefore('"')
    }

    fun string(
        name: String,
        vararg values: Any,
    ): String = resources.getString(resources.getIdentifier(name, "string", APP), *values)

    /** The type the manifest of the installed app declares for [service]. */
    fun declaredType(service: String): Int =
        context.packageManager.getServiceInfo(ComponentName(APP, service), 0).foregroundServiceType

    fun servicesInForeground(): List<InForeground> =
        shell("dumpsys activity services $APP")
            .split("* ServiceRecord{")
            .filter { "isForeground=true" in it }
            .map { record ->
                val type = Regex("types=0x([0-9a-fA-F]+)").find(record)?.groupValues?.get(1)
                InForeground(record.substringAfter("$APP/").substringBefore(' ').trimEnd('}'), (type ?: "0").toInt(HEX))
            }

    fun notifications(): List<Shown> =
        shell("dumpsys notification --noredact")
            .substringAfter("Notification List:", "")
            .split(Regex("\\n {2}(?=\\S)"))
            .first()
            .split("NotificationRecord(")
            .filter { "pkg=$APP " in it }
            .mapNotNull { record -> extra(record, "title")?.let { Shown(it, extra(record, "text")) } }

    private fun extra(
        record: String,
        name: String,
    ): String? = Regex("android\\.$name=String \\((.*)\\)").find(record)?.groupValues?.get(1)

    /** The log of the device since [mark], of the buffer the system writes to. */
    fun systemLogSince(mark: String): String = shell("logcat -d -b main,system -T $mark")

    /** Whether a [service] of the app left the foreground since [mark]. */
    fun hasLeftForeground(
        service: String,
        mark: String,
    ): Boolean =
        shell("logcat -d -b events -T $mark -s am_foreground_service_stop")
            .lineSequence()
            .any { "$APP/$service," in it }

    /** Now, as `logcat -T` takes it: seconds since the epoch. */
    fun mark(): String = shell("date +%s.%3N").trim()

    /** Clicks what shows [text] in any window; false while nothing does. */
    fun click(text: String): Boolean {
        val shown = find { it.text?.toString() == text } ?: return false
        val target = generateSequence(shown) { it.parent }.firstOrNull { it.isClickable } ?: return false
        return target.performAction(AccessibilityNodeInfo.ACTION_CLICK)
    }

    /** Clicks the view [id] in any window; false while it is not there. */
    fun clickId(id: String): Boolean =
        find { it.viewIdResourceName == id }?.performAction(AccessibilityNodeInfo.ACTION_CLICK) ?: false

    /**
     * Every window on screen, the front one first, for the message of a failure: a dialog of the
     * system over the app ("isn't responding") is named by its title (#1017).
     */
    fun windowsOnScreen(): String =
        automation.windows
            .joinToString { window ->
                val owner = window.root?.packageName ?: "no readable content"
                "'${window.title}' ($owner${if (window.isActive) ", active" else ""})"
            }.ifEmpty { "none" }

    /** The package of the window that has the focus. */
    fun packageInFront(): String? = automation.rootInActiveWindow?.packageName?.toString()

    private fun find(wanted: (AccessibilityNodeInfo) -> Boolean): AccessibilityNodeInfo? {
        val pending = ArrayDeque(automation.windows.mapNotNull { it.root })
        while (pending.isNotEmpty()) {
            val node = pending.removeFirst()
            if (wanted(node)) return node
            repeat(node.childCount) { index -> node.getChild(index)?.let(pending::add) }
        }
        return null
    }

    private companion object {
        const val POST_NOTIFICATIONS = "android.permission.POST_NOTIFICATIONS"
        const val HEX = 16

        /** Where WorkManager keeps its jobs. */
        const val WORK_NAMESPACE = "androidx.work.systemjobscheduler"

        /** For the process to start and WorkManager to log its works. */
        const val DIAGNOSTICS_MILLIS = 5_000L
    }
}
