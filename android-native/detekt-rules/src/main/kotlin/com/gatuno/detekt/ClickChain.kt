package com.gatuno.detekt

import org.jetbrains.kotlin.com.intellij.psi.PsiElement
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression
import org.jetbrains.kotlin.psi.psiUtil.collectDescendantsOfType

internal val CLICK_MODIFIERS = setOf("clickable", "combinedClickable", "toggleable", "selectable")

/** The whole `Modifier.a().b()` chain that [call] is a link of (order does not matter to the rules). */
internal fun chainOf(call: KtCallExpression): PsiElement {
    var top: PsiElement = call
    while (top.parent is KtDotQualifiedExpression) top = top.parent
    return top
}

internal fun PsiElement.callsNamed(vararg names: String): List<KtCallExpression> =
    collectDescendantsOfType<KtCallExpression>().filter { it.calleeExpression?.text in names }
