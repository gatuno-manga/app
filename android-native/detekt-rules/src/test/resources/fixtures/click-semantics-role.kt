package fixtures

import androidx.compose.foundation.selectable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role

fun choice(modifier: Modifier): Modifier = modifier.selectable(selected = true, role = Role.RadioButton, onClick = {})
