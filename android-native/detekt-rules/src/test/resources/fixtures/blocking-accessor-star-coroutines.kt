package fixtures

import android.content.Context
import com.gatuno.core.start.awaitCore
import kotlinx.coroutines.*

class Waiting(private val context: Context, private val scope: CoroutineScope) {
    fun start() {
        scope.launch { awaitCore(context) }
    }
}
