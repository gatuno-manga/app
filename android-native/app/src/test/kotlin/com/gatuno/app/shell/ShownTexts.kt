package com.gatuno.app.shell

import android.view.View
import android.view.ViewGroup
import android.view.inspector.WindowInspector
import androidx.compose.ui.node.RootForTest
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.core.view.children

private fun texts(node: SemanticsNode): List<String> =
    node.config
        .getOrNull(SemanticsProperties.Text)
        .orEmpty()
        .map { it.text } + node.children.flatMap(::texts)

private fun texts(view: View): List<String> =
    when {
        view.visibility != View.VISIBLE -> emptyList()
        view is RootForTest -> texts(view.semanticsOwner.unmergedRootSemanticsNode)
        view is ViewGroup -> view.children.flatMap(::texts).toList()
        else -> emptyList()
    }

/** The texts of every window of the process that is on the screen. */
internal fun shownTexts(): List<String> = WindowInspector.getGlobalWindowViews().flatMap(::texts)

/**
 * For a test that draws with the frames of the process and not with those of a Compose rule. Compose has
 * one frame dispatcher for the process, and a test that ends with a frame asked for leaves it waiting
 * for ever. A name that no other test instruments gives these tests a class loader of their own.
 */
internal const val OWN_SANDBOX = "com.gatuno.own.sandbox"
