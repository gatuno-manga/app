package com.gatuno.app.shell

import android.app.Activity
import android.view.View
import android.view.inspector.WindowInspector
import androidx.annotation.MainThread

/**
 * What the app has on the screen, taken off it for a while: the content of [activity] and every other
 * window of the process, which are the dialogs, sheets and menus over it. A view that is not visible is
 * not drawn, takes no touch and no focus, and is not told to a screen reader.
 */
@MainThread
internal class HiddenWindows(
    private val activity: Activity,
) {
    private var hidden = emptyList<View>()

    fun hide() {
        val content: View = activity.findViewById(android.R.id.content)
        val others = WindowInspector.getGlobalWindowViews() - activity.window.decorView
        val now = (others + content).filter { it.visibility == View.VISIBLE }
        now.forEach { it.visibility = View.INVISIBLE }
        hidden = hidden + now
    }

    /** Shows all of it again; a window that was closed meanwhile is only forgotten. */
    fun showAll() = show(hidden)

    /** Shows the content alone: the other windows belong to screens that are gone, and close on their own. */
    fun showContent() = show(hidden.filter { it.id == android.R.id.content })

    private fun show(views: List<View>) {
        views.forEach { it.visibility = View.VISIBLE }
        hidden = emptyList()
    }
}
