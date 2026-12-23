package fixtures

import android.content.Context
import com.gatuno.core.start.awaitCore
import kotlinx.coroutines.runBlocking

class AccessorTest(private val context: Context) {
    fun core(): Any = runBlocking { awaitCore(context) }
}
