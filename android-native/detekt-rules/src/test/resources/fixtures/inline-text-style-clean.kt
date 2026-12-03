package fixtures

import androidx.compose.ui.text.TextStyle

fun bolder(base: TextStyle): TextStyle = base.copy(letterSpacing = base.letterSpacing)
