package fixtures

import androidx.compose.foundation.clickable
import androidx.compose.ui.Modifier

fun tappable(modifier: Modifier): Modifier = modifier.clickable(onClickLabel = "Open") { }
