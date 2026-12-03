package fixtures

import androidx.compose.material3.Switch
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
fun Toggle(modifier: Modifier = Modifier) {
    Switch(checked = true, onCheckedChange = null, modifier = modifier)
}
