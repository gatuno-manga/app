package com.gatuno.testing.fakes

import com.gatuno.core.ffi.DiagnosticsScreen
import com.gatuno.core.ffi.LogFileList
import com.gatuno.core.ffi.NoHandle

/**
 * A [DiagnosticsScreen] with no Rust object behind it (#425). `logFiles` needs a script:
 * `script.answer("logFiles") { LogFileList(listOf("/logs/gatuno.log")) }`.
 */
open class FakeDiagnosticsScreen : DiagnosticsScreen(NoHandle) {
    val script = FakeScreenObject(Unit)

    override suspend fun logFiles(): LogFileList = script.command("logFiles")

    override fun close() = script.close()
}
