package fixtures

import android.content.Context
import com.gatuno.core.start.awaitCore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

class Waiting(private val context: Context, private val scope: CoroutineScope) {
    suspend fun core(): Any = awaitCore(context)

    fun start() {
        scope.launch { awaitCore(context) }
    }
}
