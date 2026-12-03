package fixtures

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp

fun tiny(modifier: Modifier): Modifier = modifier.clickable(role = Role.Button) { }.sizeIn(minWidth = 24.dp)
