package fixtures

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
fun FourDataParams(first: Int, second: Int, third: Int, fourth: Int, modifier: Modifier = Modifier) {
    println("$first $second $third $fourth $modifier")
}
