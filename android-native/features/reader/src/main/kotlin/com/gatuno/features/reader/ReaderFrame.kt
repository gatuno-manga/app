package com.gatuno.features.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderNotReady
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.components.atoms.LoadingIndicator
import com.gatuno.designsystem.components.atoms.LoadingSize
import com.gatuno.designsystem.components.molecules.ErrorView
import com.gatuno.designsystem.components.molecules.FailureText
import com.gatuno.designsystem.components.molecules.OfflineEmptyView
import com.gatuno.designsystem.components.molecules.reading.ReadingTheme
import com.gatuno.designsystem.components.molecules.reading.readingPalette
import com.gatuno.designsystem.error.errorMessage
import com.gatuno.designsystem.theme.GatunoColors
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.designsystem.theme.ReaderPalette
import com.gatuno.designsystem.theme.gatunoColors
import com.gatuno.featureapi.window.SystemBarBackground

private const val PLACEHOLDER_ALPHA = 0.1f

/**
 * [opensWhereLeft] says that the destination named no page, so the chapter opens where it was left.
 * The rest is what the views of the frame send up: Back is the shell's, [onOpenSettings] opens the settings
 * sheet, for the one settings button of the text reader, in its bottom bar (#478; the image reader has
 * none, `READ-G2`), and the rest go to the ViewModel.
 */
@Immutable
internal data class ReaderActions(
    val onRetry: () -> Unit,
    val onBack: () -> Unit,
    val onOpenSettings: () -> Unit = {},
    val onPrevious: () -> Unit = {},
    val onNext: () -> Unit = {},
    val onPageVisible: (Int) -> Unit = {},
    val onScrolled: () -> Unit = {},
    val opensWhereLeft: Boolean = false,
    val onBackToBook: (BookId) -> Unit = {},
)

/**
 * The content of a loaded chapter, one slot per content type: the image reader (#584), the text
 * reader (#478) and the document placeholder (#480) fill them. A slot takes the chapter and the
 * events of the frame, and creates no reader object.
 */
@Immutable
internal data class ReaderSlots(
    val image: @Composable (ReaderChapter, ReaderContentEvents) -> Unit = { _, _ -> },
    val text: @Composable (ReaderChapter, ReaderContentEvents) -> Unit = { _, _ -> },
    val document: @Composable (ReaderChapter, ReaderContentEvents) -> Unit = { _, _ -> },
)

/**
 * The palette of a reader theme, the one its swatch shows. The standard theme is the default, also
 * while the theme is not known yet, and has the colours of the app theme (`READ-C17`).
 */
@Composable
@ReadOnlyComposable
internal fun ReaderTheme?.palette(): ReaderPalette =
    readingPalette(
        when (this) {
            null, ReaderTheme.STANDARD -> ReadingTheme.Standard
            ReaderTheme.SEPIA -> ReadingTheme.Sepia
            ReaderTheme.CREAM -> ReadingTheme.Cream
            ReaderTheme.HIGH_CONTRAST -> ReadingTheme.HighContrast
        },
    )

/**
 * The frame every reader shares (`READ-C2`, `READ-C3`, `READ-C4`, `READ-O2`, `READ-O3`): a
 * spinner while the chapter loads, the error view for a failure or a chapter the server has not
 * finished, the offline view, and, once loaded, the slot of the chapter's content type and
 * nothing else. It draws with the palette of [theme], so a change of the theme, or of the app
 * theme under the standard one, shows at once. The icons of the system bars follow the same
 * palette. A loaded chapter has the overlay bars over it ([ReaderContent]), hidden as it opens.
 */
@Composable
internal fun ReaderFrame(
    state: ReaderState,
    theme: ReaderTheme?,
    actions: ReaderActions,
    slots: ReaderSlots,
    modifier: Modifier = Modifier,
) {
    val palette = theme.palette()
    SystemBarBackground(palette.background)
    ReaderThemed(palette) {
        // The background of the page, not a control: there is no atom for a surface.
        @Suppress("atoms-location/warning")
        Surface(
            modifier = modifier.fillMaxSize(),
            color = MaterialTheme.colorScheme.background,
            contentColor = MaterialTheme.colorScheme.onBackground,
        ) {
            ReaderStateContent(state, actions, slots)
        }
    }
}

@Composable
private fun ReaderStateContent(
    state: ReaderState,
    actions: ReaderActions,
    slots: ReaderSlots,
) {
    when (state) {
        is ReaderState.Loading -> Box(Modifier.fillMaxSize(), Alignment.Center) { LoadingIndicator(LoadingSize.Large) }
        is ReaderState.Loaded -> ReaderContent(state.chapter, actions, slots)
        is ReaderState.NotReady -> ReaderError(FailureText(stringResource(state.reason.messageRes())), actions)
        is ReaderState.Failed -> {
            // Why, where the code says more than that something went wrong.
            val why = state.code.takeUnless { it is ErrorCode.Transient }?.let { errorMessage(it) }
            ReaderError(FailureText(stringResource(R.string.reader_load_failed), why), actions)
        }
        is ReaderState.Offline -> ReaderOffline(state.stillOffline, actions)
    }
}

@Composable
private fun ReaderError(
    text: FailureText,
    actions: ReaderActions,
) {
    ErrorView(
        text = text,
        onRetry = actions.onRetry,
        modifier = Modifier.clearOfSystemBars(),
        onBack = actions.onBack,
    )
}

@Composable
private fun ReaderOffline(
    stillOffline: UInt,
    actions: ReaderActions,
) {
    OfflineEmptyView(
        onRetry = actions.onRetry,
        modifier = Modifier.clearOfSystemBars(),
        onBack = actions.onBack,
        footer = { StillOffline(stillOffline) },
    )
}

/**
 * "Still offline." after a Retry that found the server still not answering (`READ-O3`). It is a
 * polite live region, a new node per failed try so each try is announced once, and it keeps the
 * height of a line while empty so the view does not jump.
 */
@Composable
private fun StillOffline(failedTries: UInt) {
    val message = if (failedTries > 0u) stringResource(R.string.reader_reading_still_offline) else ""
    key(failedTries) {
        Text(
            text = message,
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
            minLines = 1,
        )
    }
}

/**
 * Keeps a full-screen message of the reader off the system bars and a cutout. The reader is drawn
 * edge to edge with no bar of the shell around it, and only its background goes under them.
 */
@Composable
internal fun Modifier.clearOfSystemBars(): Modifier = windowInsetsPadding(WindowInsets.safeDrawing)

private fun ReaderNotReady.messageRes(): Int =
    when (this) {
        ReaderNotReady.PROCESSING -> R.string.reader_load_processing
        ReaderNotReady.PROCESSING_FAILED -> R.string.reader_load_processing_failed
    }

/**
 * Draws [content] with the colours of [palette], so the shared views and the readers follow the
 * reader theme. The typography and the shapes stay those of the app theme. The soft text of the
 * palette stands for both soft texts of the app theme, whose alphas are made for its own background.
 */
@Composable
private fun ReaderThemed(
    palette: ReaderPalette,
    content: @Composable () -> Unit,
) {
    val base = MaterialTheme.colorScheme
    val colors =
        base.copy(
            primary = palette.accent,
            onPrimary = palette.onAccent,
            background = palette.background,
            surface = palette.surface,
            onBackground = palette.text,
            onSurface = palette.text,
            onSurfaceVariant = palette.textSoft,
            outlineVariant = palette.border,
        )
    val gatuno = gatunoColors().reading(palette)
    MaterialTheme(colorScheme = colors) {
        CompositionLocalProvider(
            LocalGatunoColors provides gatuno,
            // The app theme sets the content colour from its own palette.
            LocalContentColor provides palette.text,
            content = content,
        )
    }
}

/**
 * The colours of the app theme as the reader [palette] has them. `text10` is the ground of a page
 * that loads, which the reader palettes have no value for.
 */
private fun GatunoColors.reading(palette: ReaderPalette): GatunoColors =
    copy(
        textMuted = palette.textSoft,
        textSecondary = palette.textSoft,
        text10 = palette.text.copy(alpha = PLACEHOLDER_ALPHA),
    )
