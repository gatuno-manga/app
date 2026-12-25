package com.gatuno.features.authentication.components.molecules

import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

/** As wide as the content of the form column, so it lines up with it. */
private val NoticeMaxWidth = 432.dp

/** Where the short notices show (`App/Molecule/Aviso/Snackbar`). The host is a polite live region. */
@Composable
internal fun Notices(
    state: SnackbarHostState,
    modifier: Modifier = Modifier,
) {
    SnackbarHost(state, modifier.padding(GatunoSpacing.lg).widthIn(max = NoticeMaxWidth)) { data ->
        Snackbar(
            shape = RoundedCornerShape(GatunoRadius.md),
            containerColor = LocalGatunoColors.current.lilac,
            contentColor = LocalGatunoColors.current.onLilac,
        ) {
            Text(data.visuals.message, style = MaterialTheme.typography.bodySmall)
        }
    }
}
