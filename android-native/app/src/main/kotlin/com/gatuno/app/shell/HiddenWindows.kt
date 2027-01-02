package com.gatuno.app.shell

import android.app.Activity
import android.view.View
import android.view.inspector.WindowInspector
import androidx.annotation.MainThread
import com.gatuno.featureapi.window.activity

/**
 * What [activity] has on the screen, taken off it for a while: its content and the windows it opened,
 * which are the dialogs, sheets and menus over it. Those of another Activity of the process stay as they
 * are: the two stop and start at different times. A view that is not visible is
 * not drawn, takes no touch and no focus, and is not told to a screen reader.
 */
@MainThread
internal class HiddenWindows(
    private val activity: Activity,
) {
    private var hidden = emptyList<View>()

    fun hide() {
        val content: View = activity.findViewById(android.R.id.content)
        val others = WindowInspector.getGlobalWindowViews().filter { it.context.activity() === activity }
        val now = (others - activity.window.decorView + content).filter { it.visibility == View.VISIBLE }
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
