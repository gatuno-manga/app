package com.gatuno.designsystem.components.atoms

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.vector.ImageVector

/**
 * What a text-carrying button shows: the label, which is also its accessible name, and an optional
 * leading icon. A label that does not say enough on its own takes a [spokenName], which replaces it
 * for a screen reader. It holds the words of [text], so voice control finds the button by them. A
 * content description on the button itself is spoken before the label, not in its place.
 */
@Immutable
data class ButtonLabel(
    val text: String,
    val icon: ImageVector? = null,
    val spokenName: String? = null,
)

/** Whether a text-carrying button takes clicks. [Loading] keeps the label as the name and announces the busy state. */
enum class ButtonState {
    Enabled,
    Disabled,
    Loading,
}

/** The colour role of an [AppTextButton] label. */
enum class AppTextButtonTone {
    /** The quiet choice, such as Cancel. */
    Neutral,

    /** The action the screen is about. */
    Primary,

    /** An action that deletes data. */
    Danger,
}

/** The colour role of an [AppOutlinedButton] label. */
enum class AppOutlinedButtonTone {
    /** A secondary action next to a primary one. */
    Neutral,

    /** An action that deletes data. */
    Danger,
}
