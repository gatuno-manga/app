package fixtures

import android.content.Context
import com.gatuno.core.start.awaitCore
import kotlinx.coroutines.runBlocking

class Blocking(private val context: Context) {
    suspend fun core(): Any = awaitCore(context)

    fun other(): Int = runBlocking { 1 }
}
