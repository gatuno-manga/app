package com.gatuno.designsystem.components.atoms

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.vector.ImageVector

/** What a text-carrying button shows: the label, which is also its accessible name, and an optional leading icon. */
@Immutable
data class ButtonLabel(
    val text: String,
    val icon: ImageVector? = null,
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
