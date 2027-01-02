package com.gatuno.designsystem.components

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.onRoot

/** What the screen shows, as pixels: `captureToImage` waits for a frame that Robolectric never draws. */
internal fun ComposeContentTestRule.drawn(): PixelMap {
    val view = (onRoot().fetchSemanticsNode().root as ViewRootForTest).view
    val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
    runOnUiThread { view.draw(Canvas(bitmap)) }
    return bitmap.asImageBitmap().toPixelMap()
}
