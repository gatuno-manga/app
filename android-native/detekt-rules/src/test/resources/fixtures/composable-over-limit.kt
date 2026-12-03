package fixtures

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
fun FiveDataParams(first: Int, second: Int, third: Int, fourth: Int, fifth: Int, modifier: Modifier = Modifier) {
    println("$first $second $third $fourth $fifth $modifier")
}
