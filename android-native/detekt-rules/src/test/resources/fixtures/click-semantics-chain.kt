package fixtures

import androidx.compose.foundation.clickable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics

fun tappable(modifier: Modifier): Modifier = modifier.semantics { contentDescription = "Open" }.clickable { }
