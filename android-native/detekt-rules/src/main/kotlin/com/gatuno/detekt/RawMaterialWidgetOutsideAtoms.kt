package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtCallExpression

/**
 * Raw Material buttons, fields and toggles are called only from atoms (#352),
 * a package with `components.atoms` segments. Everything else composes atoms.
 * Matched by call name. Parity break with `gatuno_lints`, where the Flutter
 * rule is an info: here every rule is an error (`maxIssues: 0`).
 */
class RawMaterialWidgetOutsideAtoms(config: Config = Config.empty) :
    DesignSystemRule(config, "RawMaterialWidgetOutsideAtoms", "A raw Material widget used outside atoms.") {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val name = expression.calleeExpression?.text
        if (name in RAW_WIDGETS && !expression.isInAtomsPackage() && !expression.isInTestSource()) {
            flag(expression, "Raw $name outside components.atoms; use or add an atom.")
        }
    }

    private companion object {
        val RAW_WIDGETS =
            setOf(
                "Button", "OutlinedButton", "TextButton", "ElevatedButton", "FilledTonalButton",
                "IconButton", "FilledIconButton", "FilledTonalIconButton", "OutlinedIconButton", "IconToggleButton",
                "FloatingActionButton", "SmallFloatingActionButton", "LargeFloatingActionButton",
                "ExtendedFloatingActionButton",
                "TextField", "OutlinedTextField", "BasicTextField",
                "Switch", "Checkbox", "RadioButton", "Slider",
            )
    }
}
