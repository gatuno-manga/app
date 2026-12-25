package com.gatuno.designsystem.components.molecules

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.gatuno.designsystem.components.FileTextIcon
import com.gatuno.designsystem.components.atoms.ButtonLabel

/**
 * The stand-in for a document (PDF, EPUB) the app does not open: a document icon, [message], the
 * [detail] line (the format) and one button. It takes plain strings and opens no file.
 */
@Composable
fun DocumentPlaceholderView(
    message: String,
    detail: String,
    actionLabel: String,
    onAction: () -> Unit,
    modifier: Modifier = Modifier,
) {
    EmptyView(
        icon = FileTextIcon,
        title = message,
        message = detail,
        modifier = modifier,
        action = EmptyAction(ButtonLabel(actionLabel), onAction),
    )
}
