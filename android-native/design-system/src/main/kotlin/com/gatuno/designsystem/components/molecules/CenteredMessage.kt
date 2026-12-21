package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing

/** The widest the text column of a full-screen message gets, side padding included. */
internal val MessageMaxWidth = 480.dp

/** Centres a scrolling column of at most [MessageMaxWidth] in the available space; narrower windows fill it. */
@Composable
internal fun CenteredMessage(
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Column(
            modifier =
                Modifier
                    .verticalScroll(rememberScrollState())
                    .widthIn(max = MessageMaxWidth)
                    .padding(GatunoSpacing.x2l),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            content()
        }
    }
}
