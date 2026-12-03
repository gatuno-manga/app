package fixtures

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp

fun ok(modifier: Modifier): Modifier = modifier.size(48.dp).clickable(role = Role.Button) { }
