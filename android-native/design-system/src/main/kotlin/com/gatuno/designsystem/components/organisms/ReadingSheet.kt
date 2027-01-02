package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.gatuno.designsystem.components.molecules.Notices
import com.gatuno.designsystem.theme.GatunoSpacing

/**
 * A bottom sheet of reading values (`App/Organism/Leitor/Folha de ajustes`). The handle and [title]
 * stay while [content] scrolls. It covers the page, so what goes wrong is said in [notices], inside
 * the sheet. [content] gets the `close` of [AppBottomSheet].
 */
@Composable
fun ReadingSheet(
    title: String,
    notices: SnackbarHostState,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable (close: (then: () -> Unit) -> Unit) -> Unit,
) {
    AppBottomSheet(title, onClose, modifier) { close ->
        Column(Modifier.fillMaxWidth()) {
            Title(title)
            Box {
                Box(
                    Modifier
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = GatunoSpacing.x2l)
                        .padding(bottom = GatunoSpacing.lg),
                ) {
                    content(close)
                }
                Notices(notices, Modifier.align(Alignment.BottomCenter))
            }
        }
    }
}

@Composable
private fun Title(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        modifier =
            modifier
                .padding(horizontal = GatunoSpacing.x2l)
                .padding(top = GatunoSpacing.sm, bottom = GatunoSpacing.lg)
                .semantics { heading() },
        style = MaterialTheme.typography.titleLarge,
    )
}
