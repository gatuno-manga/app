package fixtures

import com.gatuno.core.ffi.Account
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.NoHandle

class FakeAccount : Account(NoHandle)

class FakeCore : Core(NoHandle)
