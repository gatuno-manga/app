package com.gatuno.features.authentication.components.templates

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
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
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.authentication.R
import com.gatuno.designsystem.R as DesignR

/** The form column is 480 dp at most, side padding included (`AUTH-C22`). */
private val FormMaxWidth = 480.dp
private val LogoSize = 56.dp

/** The layout of sign-in and sign-up: the [AuthFrame] with the logo and the [title] above the form. */
@Composable
internal fun AuthPage(
    title: String,
    onBack: () -> Unit,
    parts: FormParts,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    AuthFrame(onBack, parts, modifier) {
        Header(title)
        content()
    }
}

/**
 * The layout of the authentication screens (#405): the back arrow, which stays, over one centred
 * column that scrolls when it does not fit above the keyboard. [parts] is told the height left.
 */
@Composable
internal fun AuthFrame(
    onBack: () -> Unit,
    parts: FormParts,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    // The background of the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))) {
            AppTopBar(title = null, back = BackAction(stringResource(R.string.authentication_auth_back), onBack))
            // The bottom inset holds the keyboard too.
            val room = Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom))
            Box(
                Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .then(room)
                    .onSizeChanged { parts.viewportHeight = it.height },
                contentAlignment = Alignment.Center,
            ) {
                FormColumn(content)
            }
        }
    }
}

/** The scrollable column of at most [FormMaxWidth] that holds the form. */
@Composable
private fun FormColumn(content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier =
            Modifier
                .widthIn(max = FormMaxWidth)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(GatunoSpacing.x2l),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
        content = content,
    )
}

@Composable
private fun Header(title: String) {
    Column(
        Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
    ) {
        Image(painterResource(DesignR.drawable.gatuno_logo), contentDescription = null, Modifier.size(LogoSize))
        Text(
            text = title,
            modifier = Modifier.semantics { heading() },
            style = MaterialTheme.typography.headlineMedium,
            color = MaterialTheme.colorScheme.onBackground,
            textAlign = TextAlign.Center,
        )
    }
}
