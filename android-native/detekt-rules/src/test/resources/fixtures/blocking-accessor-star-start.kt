package fixtures

import android.content.Context
import com.gatuno.core.start.*
import kotlinx.coroutines.runBlocking

class Waiting(private val context: Context) {
    suspend fun core(): CoreInit = awaitCore(context)

    fun other(): Int = runBlocking { 1 }
}
