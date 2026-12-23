package fixtures

import kotlinx.coroutines.runBlocking

suspend fun answer(): Int = 1

fun blocking(): Int = runBlocking { answer() }
