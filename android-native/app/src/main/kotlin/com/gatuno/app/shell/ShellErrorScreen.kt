package com.gatuno.app.shell

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.app.R
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The widest the text column gets; narrower windows fill it. */
private val ColumnMaxWidth = 480.dp

/** What the error screen says. [barTitle] is that of its top bar, for a screen that has one. */
internal data class ShellErrorWords(
    val title: String,
    val message: String,
    val barTitle: String? = null,
)

/**
 * The error screen of the shell (`HOME-C18`, `HOME-R6`): a title, a message, a back arrow with a
 * tooltip and a label (`HOME-G6`) and a button to home. The arrow and the button only call back
 * what the host gives; neither names a destination. Without [onBack] no arrow is drawn (the fatal
 * state has nothing to go back to); without [onHome] no button is drawn. With a [ShellErrorWords.barTitle] the arrow
 * is that of a top bar with that title.
 */
@Composable
internal fun ShellErrorScreen(
    words: ShellErrorWords,
    modifier: Modifier = Modifier,
    onBack: (() -> Unit)? = null,
    onHome: (() -> Unit)? = null,
) {
    // The background of the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(modifier = modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Box(Modifier.windowInsetsPadding(WindowInsets.safeDrawing)) {
            val barTitle = words.barTitle
            if (barTitle != null) {
                val back = onBack?.let { BackAction(stringResource(R.string.app_shell_error_back), it) }
                AppTopBar(barTitle, Modifier.align(Alignment.TopStart), back)
            } else if (onBack != null) {
                AppIconButton(
                    icon = ShellIcons.Back,
                    contentDescription = stringResource(R.string.app_shell_error_back),
                    onClick = onBack,
                    modifier = Modifier.align(Alignment.TopStart).padding(GatunoSpacing.sm),
                )
            }
            ErrorColumn(words, onHome, Modifier.align(Alignment.Center))
        }
    }
}

@Composable
private fun ErrorColumn(
    words: ShellErrorWords,
    onHome: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier =
            modifier
                .verticalScroll(rememberScrollState())
                .widthIn(max = ColumnMaxWidth)
                .fillMaxWidth()
                .padding(GatunoSpacing.x2l),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
    ) {
        Text(
            text = words.title,
            modifier = Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
            textAlign = TextAlign.Center,
        )
        Message(words.message)
        if (onHome != null) {
            AppButton(ButtonLabel(stringResource(R.string.app_shell_error_home)), onHome)
        }
    }
}

@Composable
private fun Message(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodyLarge,
        color = LocalGatunoColors.current.textSecondary,
        textAlign = TextAlign.Center,
    )
}
