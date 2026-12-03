package fixtures

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.size
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp

fun ok(modifier: Modifier): Modifier =
    modifier.size(32.dp).minimumInteractiveComponentSize().clickable(role = Role.Button) { }
