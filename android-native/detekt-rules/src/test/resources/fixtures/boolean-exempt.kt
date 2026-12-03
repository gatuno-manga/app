package fixtures

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

class Switch(private val state: Boolean) : java.util.function.Predicate<Boolean> {
    var current: Boolean = state

    override fun test(value: Boolean): Boolean = value == current
}

data class Holder(val flag: Boolean)

fun callback(onChange: (Boolean) -> Unit) = onChange(true)

@Composable
fun Labelled(enabled: Boolean, modifier: Modifier = Modifier) {
    println("$enabled $modifier")
}
