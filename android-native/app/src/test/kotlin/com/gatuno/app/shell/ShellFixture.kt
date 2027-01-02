package com.gatuno.app.shell

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.Popup
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import androidx.lifecycle.viewmodel.compose.viewModel
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.CoverBasis
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.GlobalState
import com.gatuno.core.ffi.GlobalStateListener
import com.gatuno.core.ffi.Guard
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.LockEnabled
import com.gatuno.core.ffi.LockEnabledListener
import com.gatuno.core.ffi.LockStatus
import com.gatuno.core.ffi.LockStatusListener
import com.gatuno.core.ffi.Mounting
import com.gatuno.core.ffi.NavigationListener
import com.gatuno.core.ffi.NavigationState
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.ServerChange
import com.gatuno.core.ffi.SignedInAnswer
import com.gatuno.core.ffi.Standing
import com.gatuno.core.ffi.StartDestination
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.book.CoverSpot
import com.gatuno.designsystem.book.CoverTransitions
import com.gatuno.designsystem.book.LocalCoverTransitions
import com.gatuno.designsystem.book.cardCover
import com.gatuno.designsystem.book.detailsCover
import com.gatuno.designsystem.components.molecules.OfflineBannerMessage
import com.gatuno.designsystem.components.molecules.OfflineEmptyView
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.HeroColors
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureRegistry
import com.gatuno.featureapi.FeatureScreen
import com.gatuno.featureapi.HoldPage
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.window.StatusBarBackground
import com.gatuno.featureapi.window.SystemBarBackground
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeApp
import com.gatuno.testing.fakes.FakeSubscription

internal val BOOK = BookId("123e4567-e89b-12d3-a456-426614174000")
internal val BOOK_2 = BookId("123e4567-e89b-12d3-a456-426614174001")

internal val DEFAULT_BROWSE = Destination.Browse(LaunchIntent(null, null))

/** The card of [BOOK] on the home. */
internal val CARD = CoverSpot(BOOK, "row")
private val COVER_SIZE = 20.dp

/** The table of #408 as the tests need it: the three tabs, and where each destination lives. */
internal object FakeTable : DestinationTable {
    override fun tabs(): List<Destination> = listOf(Destination.Home, Destination.Library, DEFAULT_BROWSE)

    override fun mounting(destination: Destination): Mounting =
        when (destination) {
            Destination.Home, Destination.Library, is Destination.Browse -> Mounting.TAB
            is Destination.Reader, is Destination.SignIn, is Destination.SignUp, is Destination.MfaChallenge,
            Destination.Welcome, Destination.Failure,
            -> Mounting.OUTSIDE_TABS
            else -> Mounting.PUSHED_IN_TAB
        }

    override fun guard(destination: Destination): Guard =
        when (destination) {
            Destination.MfaSettings, Destination.Profile, Destination.RequestsList, Destination.RequestForm ->
                Guard.SIGNED_IN_ONLY
            else -> Guard.OPEN
        }

    override fun isSettingsDetail(destination: Destination): Boolean =
        when (destination) {
            Destination.Appearance, Destination.Reading, Destination.DownloadRules, Destination.AppLock,
            Destination.MfaSettings, Destination.Profile, Destination.Certificates, Destination.About,
            -> true
            else -> false
        }
}

/**
 * An `app` object the test drives like Rust: [tell] sets the navigation state (a late subscriber
 * is told the current one first), and the commands record their calls and answer as the app crate
 * does: a guest who asks for a signed-in-only destination gets sign-in with a return target.
 */
internal class WatchedApp(
    var current: NavigationState = NAV,
) : FakeApp() {
    private val listeners = mutableListOf<NavigationListener>()
    val opens = mutableListOf<Destination>()
    val signedIns = mutableListOf<ReturnTarget?>()
    private val globalListeners = mutableListOf<GlobalStateListener>()
    var globalCurrent: GlobalState = GLOBAL
    var lockEnabled = LockEnabled.ENABLED
    private val enabledListeners = mutableListOf<LockEnabledListener>()
    var popFallbackReads = 0
        private set
    var signInClosedCalls = 0
        private set

    /** What `open` answers; the default echoes the guard of the table for a guest. */
    var answerOpen: (Destination) -> Destination = { asked ->
        if (current.standing is Standing.SignedOut && FakeTable.guard(asked) == Guard.SIGNED_IN_ONLY) {
            Destination.SignIn(returnTargetOf(asked))
        } else {
            asked
        }
    }

    override fun subscribeNavigation(listener: NavigationListener): Subscription {
        listeners += listener
        listener.value(current)
        return FakeSubscription()
    }

    override fun subscribeGlobalState(listener: GlobalStateListener): Subscription {
        globalListeners += listener
        listener.value(globalCurrent)
        return FakeSubscription()
    }

    /** The lock streams of the shell: [lockEnabled], and open or locked as the cover of [current] says. */
    override fun subscribeLockEnabled(listener: LockEnabledListener): Subscription {
        enabledListeners += listener
        listener.value(lockEnabled)
        return FakeSubscription()
    }

    fun tellLockEnabled(next: LockEnabled) {
        lockEnabled = next
        enabledListeners.forEach { it.value(next) }
    }

    override fun subscribeLockStatus(listener: LockStatusListener): Subscription {
        listener.value(if (current.cover == Cover.LOCKED) LockStatus.LOCKED else LockStatus.UNLOCKED)
        return FakeSubscription()
    }

    var failPopFallback = false

    override fun popFallback(): Destination {
        popFallbackReads += 1
        if (failPopFallback) throw ErrorCode.ChangingServer()
        return Destination.Home
    }

    fun tellGlobal(next: GlobalState) {
        globalCurrent = next
        globalListeners.forEach { it.value(next) }
    }

    override fun open(asked: Destination): Destination {
        opens += asked
        return answerOpen(asked)
    }

    override fun signedIn(returnTo: ReturnTarget?): SignedInAnswer {
        signedIns += returnTo
        val destination = returnTo?.let(::destinationOf)
        return if (destination == null) {
            SignedInAnswer.CloseAuthentication
        } else {
            SignedInAnswer.ReplaceAuthenticationWith(destination)
        }
    }

    override fun signInClosed() {
        signInClosedCalls += 1
    }

    fun tell(next: NavigationState) {
        current = next
        listeners.forEach { it.value(next) }
    }
}

/** Online, no fatal error: a test changes what it needs with `copy`. */
internal val GLOBAL = GlobalState(Connection.ONLINE, null, Destination.DownloadRules)

/** Home, no cover, signed in, no server change: a test changes what it needs with `copy`. */
internal val NAV =
    NavigationState(StartDestination.HOME, Cover.CLEAR, CoverBasis.LockOff, Standing.SignedIn, ServerChange.IDLE)

internal val SIGNED_OUT = Standing.SignedOut(Destination.SettingsHub)

private fun returnTargetOf(asked: Destination): ReturnTarget? =
    when (asked) {
        Destination.RequestsList -> ReturnTarget.RequestsList
        Destination.RequestForm -> ReturnTarget.RequestForm
        Destination.Profile -> ReturnTarget.Profile
        Destination.MfaSettings -> ReturnTarget.MfaSettings
        else -> null
    }

private fun destinationOf(target: ReturnTarget): Destination =
    when (target) {
        ReturnTarget.RequestsList -> Destination.RequestsList
        ReturnTarget.RequestForm -> Destination.RequestForm
        ReturnTarget.Profile -> Destination.Profile
        ReturnTarget.MfaSettings -> Destination.MfaSettings
        is ReturnTarget.BookDetails -> Destination.BookDetails(target.bookId)
    }

/** The name a stand-in screen shows for [destination]. */
internal fun nameOf(destination: Destination): String =
    when (destination) {
        is Destination.BookDetails -> "BookDetails ${destination.bookId.value.takeLast(1)}"
        is Destination.Browse -> "Browse"
        is Destination.SignIn -> "SignIn"
        else -> destination::class.simpleName ?: "?"
    }

/**
 * A feature entry that draws every destination as a stand-in: its name, the "tab reselected"
 * count, a counter that lives in the screen's saved state, a text field and a list that scrolls.
 * [contexts] keeps the context each screen was given, so a test can call its navigator the way the
 * screen would.
 */
internal class StandIns : FeatureEntry {
    override val id = "stand-ins"
    val contexts = mutableMapOf<String, ScreenContext>()
    val composed = mutableListOf<String>()

    /** The screens that entered the composition, once each time they did. */
    val entered = mutableListOf<String>()

    /** What each screen shares the covers of its cards with (#450). */
    val covers = mutableMapOf<String, CoverTransitions?>()

    /** The screens that ask for the system bars, as a reader does, and the background they ask with. */
    val barBackgrounds = mutableStateMapOf<String, Color>()
    var focused by mutableStateOf(false)

    /** Whether the home has a dialog open, and a menu: each is a window of its own. */
    var dialog by mutableStateOf(false)
    var menu by mutableStateOf(false)

    /** Whether the home has a sheet open that it draws only while it is started, as `BookActionsHost` does. */
    var sheet by mutableStateOf(false)

    /** The screens that say nothing is saved, in place of what they draw. */
    val nothingSaved = mutableStateListOf<String>()

    /** The screens that give the offline banner words of their own, and those words. */
    val bannerWords = mutableStateMapOf<String, Int>()

    /** The screens with a picture behind the status bar, as the page of a book has. */
    val pictures = mutableStateListOf<String>()

    /** The screens whose ViewModel was created, and those whose ViewModel was cleared, in order. */
    val created = mutableListOf<String>()
    val cleared = mutableListOf<String>()

    /** The screens that hold the ways out, and those that were asked to say why, in order (#866). */
    val holding = mutableStateListOf<String>()
    val told = mutableListOf<String>()

    /** The screens with something of their own to do on back, and those that did it. */
    val takingBack = mutableStateListOf<String>()
    val tookBack = mutableListOf<String>()

    override fun screen(destination: Destination): FeatureScreen =
        { context ->
            covers[nameOf(destination)] = LocalCoverTransitions.current
            barBackgrounds[nameOf(destination)]?.let { SystemBarBackground(it) }
            if (nameOf(destination) in pictures) StatusBarBackground(HeroColors.scrim)
            SharedCover(destination)
            bannerWords[nameOf(destination)]?.let { OfflineBannerMessage(it) }
            if (nameOf(destination) in nothingSaved) {
                OfflineEmptyView(onRetry = {})
            } else {
                StandIn(destination, nameOf(destination), context)
            }
            if (destination == Destination.Home) {
                if (dialog) Dialog(onDismissRequest = {}) { Text("dialog Home") }
                if (menu) Popup { Text("popup Home") }
                if (sheet) StartedSheet()
            }
        }

    @Composable
    private fun StartedSheet() {
        val lifecycle by LocalLifecycleOwner.current.lifecycle
            .currentStateAsState()
        if (lifecycle.isAtLeast(Lifecycle.State.STARTED)) Dialog(onDismissRequest = {}) { Text("sheet Home") }
    }

    /** The cover of [BOOK], on its card of the home and on its details: the two ends of `BOOK-C12`. */
    @Composable
    private fun SharedCover(destination: Destination) =
        when (destination) {
            Destination.Home -> Box(Modifier.cardCover(CARD).size(COVER_SIZE).testTag("cover Home"))
            is Destination.BookDetails ->
                Box(Modifier.detailsCover(destination.bookId).size(COVER_SIZE).testTag("cover BookDetails"))
            else -> Unit
        }

    @Composable
    private fun Enter(name: String) {
        composed += name
        remember { entered += name }
    }

    @Composable
    private fun StandIn(
        destination: Destination,
        name: String,
        context: ScreenContext,
    ) {
        contexts[name] = context
        viewModel(key = name) { Probe { cleared += name }.also { created += name } }
        Enter(name)
        BackHandler(enabled = name in takingBack) { tookBack += name }
        HoldPage(context.holds, if (name in holding) ({ told += name }) else null)
        var count by rememberSaveable { mutableIntStateOf(0) }
        var text by rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(TextFieldValue("")) }
        Column {
            Text("screen $name")
            Text("pane $name ${context.pane::class.simpleName}")
            if (destination == Destination.SettingsHub) SettingsRows(context)
            Text("reselect $name ${context.tabReselected.count}")
            Text("count $name $count")
            Button(onClick = { count += 1 }) { Text("inc $name") }
            BasicTextField(
                value = text,
                onValueChange = { text = it },
                modifier = Modifier.testTag("field $name").onFocusChanged { focused = it.hasFocus },
            )
            LazyColumn(Modifier.height(LIST_HEIGHT).testTag("list $name")) {
                items(LIST_LINES) { Text("line $name $it") }
            }
        }
    }
}

/** The stand-in of a screen's ViewModel: it only reports its end. */
private class Probe(
    private val onCleared: () -> Unit,
) : ViewModel() {
    override fun onCleared() = onCleared.invoke()
}

private val LIST_HEIGHT = 60.dp
private const val LIST_LINES = 50

private val SETTINGS_ROWS = listOf(Destination.Profile, Destination.DownloadRules, Destination.AppLock)

/** The rows of the settings list: a tap opens the sub-page, and the open one is selected. */
@Composable
private fun SettingsRows(context: ScreenContext) {
    val selected = (context.pane as? PanePlacement.ListPane)?.selected
    SETTINGS_ROWS.forEach { row ->
        Text(
            "row ${nameOf(row)}",
            Modifier.selectable(selected = row == selected, role = Role.Tab) { context.navigator.open(row) },
        )
    }
}

/** The pieces a shell test needs, wired the way `MainActivity` wires the real ones. */
internal class ShellFixture(
    val app: WatchedApp = WatchedApp(),
) {
    val core: Core = FakeCore().apply { app = this@ShellFixture.app }
    val screens = StandIns()
    val registry = FeatureRegistry(listOf(screens))
    var controller: ShellController? = null

    /** What holds the app back on a return; the tests of the shell alone have none. */
    var gate: ReturnGate? = null

    /** What the system asks the app to open. */
    val requests = OpenRequests()

    @Composable
    fun Shell(
        width: Dp,
        modifier: Modifier = Modifier,
        options: ShellOptions = ShellOptions(),
    ) {
        val deps =
            remember { ShellDeps(core, registry, FakeTable, gate = gate, requests = requests) }
        val wired =
            remember(options) {
                ShellOptions(options.covers, options.dropSavedNavigation) {
                    controller = it
                    options.onReady(it)
                }
            }
        GatunoTheme(ThemeChoice.Light, false) {
            Box(modifier.width(width)) { ShellHost(deps, options = wired) }
        }
    }

    val shell get() = checkNotNull(controller)

    companion object {
        val COMPACT = 400.dp
        val WIDE = 800.dp
    }
}
