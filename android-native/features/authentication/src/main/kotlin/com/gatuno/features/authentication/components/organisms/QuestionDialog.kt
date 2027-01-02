package com.gatuno.features.authentication.components.organisms

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.BasicAlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.designsystem.R as DesignR

/** Below this height the buttons of a dialog do not fit above the keyboard with its field. */
private val ShortWindow = 480.dp

/** The widest a dialog of Material is. */
private val ShortDialogWidth = 560.dp

/** What a dialog asks: the action that says yes, in its tone, and the way out. [parts] is told the height left. */
internal data class Question(
    val confirm: FormAction,
    val tone: AppTextButtonTone,
    val onCancel: () -> Unit,
    val parts: FormParts,
)

/** `App/Organism/Diálogo/Confirmação`, above the keyboard. The title scrolls with the content. */
@Composable
internal fun QuestionDialog(
    question: Question,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    if (LocalWindowInfo.current.containerDpSize.height < ShortWindow) {
        return ShortQuestionDialog(question, modifier, content)
    }
    val shape = RoundedCornerShape(GatunoRadius.xl)
    AlertDialog(
        onDismissRequest = question.onCancel,
        confirmButton = { ConfirmButton(question) },
        modifier = modifier.imePadding().border(1.dp, LocalGatunoColors.current.text10, shape),
        dismissButton = { CancelButton(question) },
        text = { QuestionBody(question.parts, content = content) },
        shape = shape,
        containerColor = MaterialTheme.colorScheme.surface,
        // The dialog makes room for the keyboard itself.
        properties = DialogProperties(decorFitsSystemWindows = false),
    )
}

/**
 * The dialog of a short window, such as a phone in landscape, where the keyboard leaves room for one
 * field. The buttons scroll too, and there is little padding: with a large font either would hide the
 * typed code. It is wider than the other, so the label of the field stays on one line.
 */
@OptIn(ExperimentalMaterial3Api::class) // BasicAlertDialog
@Composable
private fun ShortQuestionDialog(
    question: Question,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    BasicAlertDialog(
        onDismissRequest = question.onCancel,
        modifier = modifier.safeDrawingPadding().widthIn(max = ShortDialogWidth).fillMaxWidth(),
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        // A panel over the page, not a control: there is no atom for a surface.
        @Suppress("atoms-location/warning")
        Surface(
            shape = RoundedCornerShape(GatunoRadius.xl),
            color = MaterialTheme.colorScheme.surface,
            contentColor = MaterialTheme.colorScheme.onSurfaceVariant,
            border = BorderStroke(1.dp, LocalGatunoColors.current.text10),
        ) {
            ProvideTextStyle(MaterialTheme.typography.bodyMedium) { ShortQuestionBody(question, content = content) }
        }
    }
}

@Composable
internal fun ShortQuestionBody(
    question: Question,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    QuestionBody(question.parts, modifier.padding(horizontal = GatunoSpacing.x2l, vertical = GatunoSpacing.xs)) {
        content()
        ScrolledButtons(question)
    }
}

@Composable
private fun QuestionBody(
    parts: FormParts,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier.onSizeChanged { parts.viewportHeight = it.height }.verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        content = content,
    )
}

@Composable
private fun ColumnScope.ScrolledButtons(question: Question) {
    Row(Modifier.align(Alignment.End)) {
        CancelButton(question)
        ConfirmButton(question)
    }
}

@Composable
private fun ConfirmButton(question: Question) =
    AppTextButton(ButtonLabel(question.confirm.label), question.confirm.onClick, tone = question.tone)

@Composable
private fun CancelButton(question: Question) =
    AppTextButton(ButtonLabel(stringResource(DesignR.string.common_cancel)), question.onCancel)
