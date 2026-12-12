package fixtures

import com.gatuno.core.ffi.Core

class Screen(private val core: Core) {
    val version = core.version()
}
