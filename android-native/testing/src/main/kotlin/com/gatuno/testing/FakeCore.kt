package com.gatuno.testing

import com.gatuno.core.ffi.Account
import com.gatuno.core.ffi.App
import com.gatuno.core.ffi.AppLock
import com.gatuno.core.ffi.Authentication
import com.gatuno.core.ffi.BookDetails
import com.gatuno.core.ffi.BookRequests
import com.gatuno.core.ffi.Browse
import com.gatuno.core.ffi.Certificates
import com.gatuno.core.ffi.Content
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.CoreInfo
import com.gatuno.core.ffi.Device
import com.gatuno.core.ffi.Downloads
import com.gatuno.core.ffi.Home
import com.gatuno.core.ffi.Http
import com.gatuno.core.ffi.Images
import com.gatuno.core.ffi.LibraryShelf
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
import com.gatuno.testing.fakes.FakeAccount
import com.gatuno.testing.fakes.FakeApp
import com.gatuno.testing.fakes.FakeAppLock
import com.gatuno.testing.fakes.FakeAuthentication
import com.gatuno.testing.fakes.FakeBookDetails
import com.gatuno.testing.fakes.FakeBookRequests
import com.gatuno.testing.fakes.FakeBrowse
import com.gatuno.testing.fakes.FakeCertificates
import com.gatuno.testing.fakes.FakeContent
import com.gatuno.testing.fakes.FakeCoreInfo
import com.gatuno.testing.fakes.FakeDevice
import com.gatuno.testing.fakes.FakeDownloads
import com.gatuno.testing.fakes.FakeHome
import com.gatuno.testing.fakes.FakeHttp
import com.gatuno.testing.fakes.FakeImages
import com.gatuno.testing.fakes.FakeLibrary
import com.gatuno.testing.fakes.FakeLogging
import com.gatuno.testing.fakes.FakePreferences
import com.gatuno.testing.fakes.FakeProfile
import com.gatuno.testing.fakes.FakeProgress
import com.gatuno.testing.fakes.FakeReader
import com.gatuno.testing.fakes.FakeRealtime
import com.gatuno.testing.fakes.FakeSession
import com.gatuno.testing.fakes.FakeSettings
import com.gatuno.testing.fakes.FakeStore

/**
 * A [Core] for JVM and Robolectric tests, which cannot load the Rust library. It subclasses the
 * generated class through the `NoHandle` constructor and returns a fake from each accessor.
 * Assign a property to give a test its own fake of that object, for example
 * `core.session = object : FakeSession() { ... }`.
 */
@Suppress("TooManyFunctions") // one accessor per crate, mirroring `Core`
open class FakeCore : Core(NoHandle) {
    var account: Account = FakeAccount()
    var app: App = FakeApp()
    var appLock: AppLock = FakeAppLock()
    var authentication: Authentication = FakeAuthentication()
    var bookDetails: BookDetails = FakeBookDetails()
    var bookRequests: BookRequests = FakeBookRequests()
    var browse: Browse = FakeBrowse()
    var certificates: Certificates = FakeCertificates()
    var content: Content = FakeContent()
    var coreInfo: CoreInfo = FakeCoreInfo()
    var device: Device = FakeDevice()
    var downloads: Downloads = FakeDownloads()
    var home: Home = FakeHome()
    var http: Http = FakeHttp()
    var images: Images = FakeImages()
    var library: LibraryShelf = FakeLibrary()
    var logging: Logging = FakeLogging()
    var preferences: Preferences = FakePreferences()
    var profile: Profile = FakeProfile()
    var progress: Progress = FakeProgress()
    var reader: Reader = FakeReader()
    var realtime: Realtime = FakeRealtime()
    var session: Session = FakeSession()
    var settings: Settings = FakeSettings()
    var store: Store = FakeStore()

    override fun `account`(): Account = account

    override fun `app`(): App = app

    override fun `appLock`(): AppLock = appLock

    override fun `authentication`(): Authentication = authentication

    override fun `bookDetails`(): BookDetails = bookDetails

    override fun `bookRequests`(): BookRequests = bookRequests

    override fun `browse`(): Browse = browse

    override fun `certificates`(): Certificates = certificates

    override fun `content`(): Content = content

    override fun `coreInfo`(): CoreInfo = coreInfo

    override fun `device`(): Device = device

    override fun `downloads`(): Downloads = downloads

    override fun `home`(): Home = home

    override fun `http`(): Http = http

    override fun `images`(): Images = images

    override fun `library`(): LibraryShelf = library

    override fun `logging`(): Logging = logging

    override fun `preferences`(): Preferences = preferences

    override fun `profile`(): Profile = profile

    override fun `progress`(): Progress = progress

    override fun `reader`(): Reader = reader

    override fun `realtime`(): Realtime = realtime

    override fun `session`(): Session = session

    override fun `settings`(): Settings = settings

    override fun `store`(): Store = store

    override fun version(): String = "fake"
}
