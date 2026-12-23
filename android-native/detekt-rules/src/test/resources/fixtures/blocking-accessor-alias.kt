package fixtures

import android.content.Context
import com.gatuno.core.start.awaitCore as core

class Blocking(private val context: Context) {
    fun now(): Any = kotlinx.coroutines.runBlocking(kotlinx.coroutines.Dispatchers.IO) { core(context) }
}
