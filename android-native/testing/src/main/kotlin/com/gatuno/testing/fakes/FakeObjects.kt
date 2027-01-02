package com.gatuno.testing.fakes

import com.gatuno.core.ffi.Account
import com.gatuno.core.ffi.App
import com.gatuno.core.ffi.AppLock
import com.gatuno.core.ffi.Authentication
import com.gatuno.core.ffi.BookDetails
import com.gatuno.core.ffi.BookRequests
import com.gatuno.core.ffi.Browse
import com.gatuno.core.ffi.Certificates
import com.gatuno.core.ffi.Content
import com.gatuno.core.ffi.CoreInfo
import com.gatuno.core.ffi.Device
import com.gatuno.core.ffi.Downloads
import com.gatuno.core.ffi.Home
import com.gatuno.core.ffi.Http
import com.gatuno.core.ffi.Images
import com.gatuno.core.ffi.LibraryShelf
import com.gatuno.core.ffi.LockChoices
import com.gatuno.core.ffi.LockChoicesListener
import com.gatuno.core.ffi.Logging
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.Preferences
import com.gatuno.core.ffi.Profile
import com.gatuno.core.ffi.Progress
import com.gatuno.core.ffi.Reader
import com.gatuno.core.ffi.Realtime
import com.gatuno.core.ffi.Session
import com.gatuno.core.ffi.Settings
import com.gatuno.core.ffi.Store
import com.gatuno.core.ffi.Subscription
import java.util.concurrent.atomic.AtomicInteger

// One fake per generated object, written the same way: subclass the generated class through
// the `NoHandle` constructor and override what a test needs. A method that is not overridden
// calls Rust with no handle and fails the test. A fake names no member that only the debug
// bindings have (`probePanic` and its probe object), so this module compiles for both variants.
// A later task adds the fake of its own generated class next to these.

/** A [Account] with no Rust object behind it. */
open class FakeAccount : Account(NoHandle)

/** A [App] with no Rust object behind it. */
open class FakeApp : App(NoHandle)

/** A [AppLock] with no Rust object behind it; no choice of it went back to its default. */
open class FakeAppLock : AppLock(NoHandle) {
    override fun subscribeChoices(listener: LockChoicesListener): Subscription {
        listener.value(LockChoices.KEPT)
        return FakeSubscription()
    }

    override fun answerChoices() = Unit
}

/** A [Authentication] with no Rust object behind it. */
open class FakeAuthentication : Authentication(NoHandle)

/** A [BookDetails] with no Rust object behind it. */
open class FakeBookDetails : BookDetails(NoHandle)

/** A [BookRequests] with no Rust object behind it. */
open class FakeBookRequests : BookRequests(NoHandle)

/** A [Browse] with no Rust object behind it. */
open class FakeBrowse : Browse(NoHandle)

/** A [Certificates] with no Rust object behind it. */
open class FakeCertificates : Certificates(NoHandle)

/** A [Content] with no Rust object behind it. */
open class FakeContent : Content(NoHandle)

/** A [CoreInfo] with no Rust object behind it. */
open class FakeCoreInfo : CoreInfo(NoHandle)

/** A [Device] with no Rust object behind it. */
open class FakeDevice : Device(NoHandle)

/** A [Downloads] with no Rust object behind it. */
open class FakeDownloads : Downloads(NoHandle)

/** A [Home] with no Rust object behind it. */
open class FakeHome : Home(NoHandle)

/** A [Http] with no Rust object behind it. */
open class FakeHttp : Http(NoHandle)

/** A [Images] with no Rust object behind it. */
open class FakeImages : Images(NoHandle)

/** A [LibraryShelf] with no Rust object behind it. */
open class FakeLibrary : LibraryShelf(NoHandle)

/** A [Logging] with no Rust object behind it. */
open class FakeLogging : Logging(NoHandle)

/** A [Preferences] with no Rust object behind it. */
open class FakePreferences : Preferences(NoHandle)

/** A [Profile] with no Rust object behind it. */
open class FakeProfile : Profile(NoHandle)

/** A [Progress] with no Rust object behind it. */
open class FakeProgress : Progress(NoHandle)

/** A [Reader] with no Rust object behind it. */
open class FakeReader : Reader(NoHandle)

/** A [Realtime] with no Rust object behind it. */
open class FakeRealtime : Realtime(NoHandle)

/** A [Session] with no Rust object behind it. */
open class FakeSession : Session(NoHandle)

/** A [Settings] with no Rust object behind it. */
open class FakeSettings : Settings(NoHandle)

/** A [Store] with no Rust object behind it. */
open class FakeStore : Store(NoHandle)

/**
 * A [Subscription] with no Rust object behind it, as a fake `subscribe…` call returns it. It
 * counts the calls of [cancel], so a test can tell that a collector that stopped released it.
 */
open class FakeSubscription : Subscription(NoHandle) {
    private val cancels = AtomicInteger(0)

    /** How many times [cancel] was called. */
    val cancelCount: Int get() = cancels.get()

    override fun cancel() {
        cancels.incrementAndGet()
    }
}
