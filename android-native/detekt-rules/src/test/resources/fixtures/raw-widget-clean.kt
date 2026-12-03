package fixtures

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
fun Label(modifier: Modifier = Modifier) {
    Text("Hello", modifier = modifier)
}
