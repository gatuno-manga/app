package fixtures

import androidx.compose.ui.graphics.Color

val Clear = Color.Transparent
val None = Color.Unspecified

fun faded(base: Color): Color = base.copy(alpha = 0.5f)
