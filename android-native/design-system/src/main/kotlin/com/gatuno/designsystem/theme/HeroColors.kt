package com.gatuno.designsystem.theme

import androidx.compose.ui.graphics.Color

/**
 * What is drawn over a picture in every theme (`Gatuno / Barras do sistema` in Figma). The scrim
 * darkens whatever is behind it, so the ink does not follow the theme (`DESIGN.md`, "System bars").
 */
@Suppress("MagicNumber") // a colour, as the generated tokens beside it
object HeroColors {
    /** `sistema/scrim`: with it, [ink] is 3:1 or more on a white picture. */
    val scrim: Color = Color(0x73000000)

    /** `sistema/icone-claro`. */
    val ink: Color = Color(0xFFFDFDFD)
}
