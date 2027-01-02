package com.gatuno.testing.fakes

import com.gatuno.core.ffi.DyslexiaPreset
import com.gatuno.core.ffi.Italics
import com.gatuno.core.ffi.LineWidth
import com.gatuno.core.ffi.LineWidthStepper
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.Preferences
import com.gatuno.core.ffi.ReaderFontFamily
import com.gatuno.core.ffi.ReaderNumber
import com.gatuno.core.ffi.ReaderPageException
import com.gatuno.core.ffi.ReaderPlace
import com.gatuno.core.ffi.ReaderScreen
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderStateListener
import com.gatuno.core.ffi.ReaderTextAlignment
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.core.ffi.ReaderValues
import com.gatuno.core.ffi.ReaderValuesListener
import com.gatuno.core.ffi.ReadingRuler
import com.gatuno.core.ffi.StepDirection
import com.gatuno.core.ffi.StepLimit
import com.gatuno.core.ffi.StepperUnit
import com.gatuno.core.ffi.StepperValue
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ids.ChapterId
import kotlinx.coroutines.Deferred

/**
 * A [ReaderScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#474).
 * Set `script.state` to move the screen to another state; `script.commands` has `retry`,
 * `textVisible`, `markFinished`, `pageVisible`, `scrolled`, `leave` and `finish`, and
 * `script.closed` tells the ViewModel closed it. The page requests are apart, in
 * [pageRequests], answered by [pageAnswer].
 */
@Suppress("TooManyFunctions") // one per method of the generated class
open class FakeReaderScreen(
    first: ReaderState,
) : ReaderScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): ReaderState = script.state

    override fun subscribeState(listener: ReaderStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun retry() = script.command<Unit>("retry")

    /** While set and not complete, `markFinished` does not answer: the save is still running. */
    var finishing: Deferred<Unit>? = null

    override fun textVisible(
        first: ReaderPlace,
        last: ReaderPlace,
    ) = script.command<Unit>("textVisible", first, last)

    override suspend fun markFinished() {
        script.command<Unit>("markFinished")
        finishing?.await()
    }

    /** What `currentPage` answers; `null` is the page the chapter of the state is shown at. */
    var objectPage: UInt? = null

    override fun currentPage(): UInt = objectPage ?: (script.state as? ReaderState.Loaded)?.chapter?.startPage ?: 0u

    override fun pageVisible(page: UInt) = script.command<Unit>("pageVisible", page)

    override fun scrolled() = script.command<Unit>("scrolled")

    override fun leave() = script.command<Unit>("leave")

    private val requests = mutableListOf<UInt>()
    private val reports = mutableListOf<Pair<String, UInt>>()

    /**
     * What `pageFile` answers: the path of the file of a page (see [pictureFile]). It may suspend
     * for as long as the page should load, and throws a [ReaderPageException] for a page that
     * has none. A page with no answer is a miss.
     */
    @Volatile
    var pageAnswer: suspend (UInt) -> String = { throw ReaderPageException.Miss() }

    /** The position of every `pageFile` call, in order. */
    val pageRequests: List<UInt> get() = synchronized(requests) { requests.toList() }

    /** Every report of a page file that was gone or did not decode, as its name and position. */
    val pageReports: List<Pair<String, UInt>> get() = synchronized(reports) { reports.toList() }

    override suspend fun `pageFile`(`position`: UInt): String {
        synchronized(requests) { requests += `position` }
        return pageAnswer(`position`)
    }

    /** What `mayAskPageAgain` answers; it may suspend for as long as the server is away. */
    @Volatile
    var askPageAgain: suspend (UInt) -> Boolean = { false }

    override suspend fun `mayAskPageAgain`(`position`: UInt): Boolean = askPageAgain(`position`)

    override suspend fun `reportPageMissing`(`position`: UInt) {
        synchronized(reports) { reports += "missing" to `position` }
    }

    override suspend fun `reportPageUndecodable`(`position`: UInt) {
        synchronized(reports) { reports += "undecodable" to `position` }
    }

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/** What a reader object was opened with. */
data class OpenedReader(
    val chapterId: ChapterId,
    val page: UInt?,
)

/**
 * A [com.gatuno.core.ffi.Reader] whose `open` answers a new [FakeReaderScreen] in [first] for
 * each call, and notes what it was opened with.
 */
open class FakeReaderObject(
    private val first: ReaderState,
) : FakeReader() {
    private val created = mutableListOf<FakeReaderScreen>()
    private val inputs = mutableListOf<OpenedReader>()

    /** Every screen object that was opened, in order. */
    val screens: List<FakeReaderScreen> get() = synchronized(this) { created.toList() }

    /** The chapter id and page of each `open`, in order. */
    val opened: List<OpenedReader> get() = synchronized(this) { inputs.toList() }

    /** Told each screen object as it is opened, to script it before the screen uses it. */
    var onScreen: (FakeReaderScreen) -> Unit = {}

    override fun open(
        chapterId: ChapterId,
        page: UInt?,
    ): ReaderScreen =
        synchronized(this) {
            inputs += OpenedReader(chapterId, page)
            FakeReaderScreen(first).also {
                created += it
                onScreen(it)
            }
        }
}

/**
 * A [Preferences] whose reader values are the ones of [script]: set `script.state` to change them.
 * `script.commands` has the writes; one changes no value by itself, as a write is stored before it shows.
 */
open class FakeReaderPreferences(
    first: ReaderValues = readerValues(),
) : FakePreferences() {
    val script = FakeScreenObject(first)

    override fun subscribeReaderValues(listener: ReaderValuesListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override suspend fun setReaderTheme(theme: ReaderTheme) = script.command<Unit>("setReaderTheme", theme)

    override suspend fun setFontFamily(family: ReaderFontFamily) = script.command<Unit>("setFontFamily", family)

    override suspend fun setTextAlignment(alignment: ReaderTextAlignment) =
        script.command<Unit>("setTextAlignment", alignment)

    override suspend fun setItalics(italics: Italics) = script.command<Unit>("setItalics", italics)

    override suspend fun setReadingRuler(ruler: ReadingRuler) = script.command<Unit>("setReadingRuler", ruler)

    override suspend fun setDyslexiaPreset(preset: DyslexiaPreset) = script.command<Unit>("setDyslexiaPreset", preset)

    override suspend fun stepReaderNumber(
        number: ReaderNumber,
        direction: StepDirection,
    ) = script.command<Unit>("stepReaderNumber", number, direction)
}

/** The reader values of a reader at its defaults, in [theme]. */
fun readerValues(theme: ReaderTheme = ReaderTheme.STANDARD): ReaderValues {
    fun step(
        value: Int,
        unit: StepperUnit,
    ) = StepperValue(value.toUByte(), unit, StepLimit.BETWEEN)
    return ReaderValues(
        theme = theme,
        fontFamily = ReaderFontFamily.SERIF,
        alignment = ReaderTextAlignment.LEFT,
        italics = Italics.SHOWN,
        readingRuler = ReadingRuler.DISABLED,
        dyslexiaPreset = DyslexiaPreset.DISABLED,
        fontSizeDp = step(FONT_SIZE, StepperUnit.DENSITY_PIXELS),
        lineHeightTenths = step(LINE_HEIGHT, StepperUnit.TENTHS_OF_FONT_SIZE),
        letterSpacingHundredths = step(0, StepperUnit.HUNDREDTHS_OF_EM),
        wordSpacingHundredths = step(0, StepperUnit.HUNDREDTHS_OF_EM),
        lineWidth = LineWidthStepper(LineWidth.Off, StepLimit.AT_LOWER),
    )
}

private const val FONT_SIZE = 18
private const val LINE_HEIGHT = 16
