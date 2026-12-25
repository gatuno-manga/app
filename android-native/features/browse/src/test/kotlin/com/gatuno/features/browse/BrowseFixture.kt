package com.gatuno.features.browse

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.WindowInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.unit.IntSize
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.BrowseActiveFilter
import com.gatuno.core.ffi.BrowseBook
import com.gatuno.core.ffi.BrowseBookType
import com.gatuno.core.ffi.BrowseFailure
import com.gatuno.core.ffi.BrowseFilterDraft
import com.gatuno.core.ffi.BrowseFilterOption
import com.gatuno.core.ffi.BrowseFilterOptions
import com.gatuno.core.ffi.BrowseFilterSheet
import com.gatuno.core.ffi.BrowseLabel
import com.gatuno.core.ffi.BrowseLayout
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.core.ffi.BrowseLoad
import com.gatuno.core.ffi.BrowseLogic
import com.gatuno.core.ffi.BrowseMore
import com.gatuno.core.ffi.BrowseOfflineNotice
import com.gatuno.core.ffi.BrowseQuery
import com.gatuno.core.ffi.BrowseSensitiveClass
import com.gatuno.core.ffi.BrowseSource
import com.gatuno.core.ffi.BrowseState
import com.gatuno.core.ffi.BrowseYearOperator
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.core.ffi.ProfileSummaryListener
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.imagePathsOf
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.TabReselected
import com.gatuno.featureapi.route.BrowseRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeAccount
import com.gatuno.testing.fakes.FakeBookActions
import com.gatuno.testing.fakes.FakeBrowseObject
import com.gatuno.testing.fakes.FakeBrowseScreen
import com.gatuno.testing.fakes.FakeScreenObject
import com.gatuno.testing.fakes.ScriptedImages
import com.gatuno.testing.stringRes
import kotlin.coroutines.EmptyCoroutineContext

internal val Available = BrowseLoad.Ready(BrowseMore.AVAILABLE)
internal val OnRequest = BrowseLoad.Ready(BrowseMore.ON_REQUEST)
internal val Exhausted = BrowseLoad.Ready(BrowseMore.EXHAUSTED)
internal val Refused = BrowseFailure.Failed(ErrorCode.ServerException())

internal fun bookId(number: Int) = BookId("00000000-0000-4000-8000-%012d".format(number))

internal fun book(number: Int) =
    BrowseBook(
        bookId = bookId(number),
        title = "Book $number",
        description = "About book $number",
        cover = "https://example.com/covers/$number.png",
        bookType = BrowseBookType.MANGA,
        publicationYear = 2000u,
        totalChapters = 3u,
    )

internal fun layout(
    mode: BrowseLayoutMode = BrowseLayoutMode.GRID,
    columns: Int = 2,
) = BrowseLayout(mode, columns.toUInt())

/** A list with [count] books of the server, in [load]. */
internal fun listed(
    count: Int,
    load: BrowseLoad = Exhausted,
) = BrowseState(
    query = BrowseQuery("", BrowseListSort.ADDED_NEWEST),
    books = (1..count).map(::book),
    total = count.toUInt(),
    load = load,
    source = BrowseSource.SERVER,
    offlineNotice = null,
    activeFilters = emptyList(),
    activeFilterCount = 0u,
    filterSheet = null,
    layout = layout(),
    focus = null,
    appliedLaunch = null,
)

internal fun BrowseState.noticed(notice: BrowseOfflineNotice) = copy(offlineNotice = notice)

internal fun BrowseState.filtered(vararg active: BrowseActiveFilter) =
    copy(activeFilters = active.toList(), activeFilterCount = active.size.toUInt())

internal val EmptyDraft =
    BrowseFilterDraft(
        year = null,
        yearOperator = BrowseYearOperator.AFTER,
        bookTypes = emptyList(),
        includedTags = emptyList(),
        includedTagLogic = BrowseLogic.ANY,
        excludedTags = emptyList(),
        excludedTagLogic = BrowseLogic.ANY,
        authors = emptyList(),
        authorLogic = BrowseLogic.ANY,
        sensitive = emptyList(),
    )

internal fun options(vararg names: String) = BrowseFilterOptions.Ready(names.map { BrowseFilterOption("id $it", it) })

internal fun sheet(
    draft: BrowseFilterDraft = EmptyDraft,
    tags: BrowseFilterOptions = options("Ação", "Drama"),
    authors: BrowseFilterOptions = options("Otomo"),
) = BrowseFilterSheet(
    draft = draft,
    chosen = draft.includedTags.map { BrowseActiveFilter.IncludedTag(BrowseLabel(it, it)) },
    tags = tags,
    authors = authors,
    sensitive = listOf(BrowseSensitiveClass.SAFE, BrowseSensitiveClass.ECCHI, BrowseSensitiveClass.GORE),
)

/** An account whose summary the test drives. */
internal class WatchedAccount : FakeAccount() {
    val script = FakeScreenObject<ProfileSummary>(ProfileSummary.SignedIn("Ana", null))

    override fun subscribeProfileSummary(listener: ProfileSummaryListener): Subscription =
        script.subscribe(listener::value, listener::closed)
}

internal class RecordingNavigator : Navigator {
    val opened = mutableListOf<Destination>()

    override fun open(destination: Destination) {
        opened += destination
    }

    override fun signedIn(returnTo: ReturnTarget?) = error("the books list reports no sign-in")

    override fun back() = error("the books list does not go back")
}

private class TurnedWindow(
    override val containerSize: IntSize,
) : WindowInfo {
    override val isWindowFocused = true
}

/** Holds the ViewModels as an Activity does: a new one is what process death leaves. */
internal class Owner : ViewModelStoreOwner {
    override val viewModelStore = ViewModelStore()
}

/** The books list over the fake core, with everything a test drives or reads. */
internal class BrowseFixture(
    first: BrowseState = listed(3),
) {
    val browse = FakeBrowseObject(first)
    val account = WatchedAccount()
    val bookActions = FakeBookActions()
    val navigator = RecordingNavigator()
    var reselected by mutableStateOf(TabReselected.None)

    /** The size of the window in px, when a test turns it; the real one while null. */
    var window by mutableStateOf<IntSize?>(null)
    lateinit var inputMode: InputModeManager

    /** Read when the screen is composed for the first time, so a new one shows after a recreation. */
    var owner = Owner()
    val screen: FakeBrowseScreen get() = browse.screens.last()
    val core =
        FakeCore().also {
            bookActions.install(it)
            it.browse = browse
            it.account = account
            it.images = ScriptedImages()
        }

    var state: BrowseState
        get() = screen.script.state
        set(value) {
            screen.script.state = value
        }

    /** The names of the commands the list received, in order. */
    val commands: List<String> get() = screen.script.commands.map { it.name }

    /** The argument of the last command [name]. */
    fun lastOf(name: String): Any? =
        screen.script.commands
            .last { it.name == name }
            .arguments
            .first()

    /** Shows the screen the entry answers for the books list, in a back-stack entry of its own. */
    fun show(
        rule: ComposeContentTestRule,
        route: BrowseRoute = BrowseRoute(),
        setContent: (@Composable () -> Unit) -> Unit = { rule.setContent(it) },
    ) {
        setContent { CompositionLocalProvider(LocalViewModelStoreOwner provides remember { owner }) { Host(route) } }
        rule.waitForIdle()
        // The lists of the filter sheet are read on another thread, once per revision.
        if (state.filterSheet != null) rule.waitUntil { screen.optionReads > 0 }
        rule.waitForIdle()
    }

    @Composable
    fun Host(route: BrowseRoute) {
        inputMode = LocalInputModeManager.current
        val info = window?.let { TurnedWindow(it) } ?: LocalWindowInfo.current
        CompositionLocalProvider(LocalWindowInfo provides info) { Screen(route) }
    }

    @Composable
    private fun Screen(route: BrowseRoute) {
        val screen = checkNotNull(BrowseFeature().screen(Destination.Browse(LaunchIntent(null, null))))
        GatunoTheme(ThemeChoice.Light, false) {
            ImagePathsProvider(imagePathsOf(core), EmptyCoroutineContext) {
                NavHost(rememberNavController(), startDestination = route) {
                    composable<BrowseRoute> { screen(ScreenContext(core, reselected, navigator)) }
                }
            }
        }
    }
}

/** A string resource with its arguments, as the screen formats it. */
internal fun text(
    id: Int,
    vararg arguments: Any,
): String = stringRes(id).format(*arguments)

private val isButton = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)

/** The button with [name], which is its text or its description. */
internal fun button(name: String): SemanticsMatcher = isButton and (hasText(name) or hasContentDescription(name))
