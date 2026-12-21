package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R

/** The three sizes of the loading indicator; a caller picks one, there is no free size. */
enum class LoadingSize(
    internal val diameter: Dp,
) {
    /** 20 dp, for inside a button or a footer. */
    Small(20.dp),

    /** 24 dp, for list-level and inline loading. */
    Medium(24.dp),

    /** 40 dp, for a whole page. */
    Large(40.dp),
}

/** Whether a screen reader is told about the indicator. */
enum class LoadingLabel {
    /** The indicator is the only sign of loading, so it is named "Loading". */
    Announced,

    /** Something next to it already says it, so it is left out of semantics. */
    Decorative,
}

private val StrokeWidth = 2.dp

/** A circular spinner in the primary colour. */
@Composable
fun LoadingIndicator(
    size: LoadingSize,
    modifier: Modifier = Modifier,
    label: LoadingLabel = LoadingLabel.Announced,
) {
    val semanticsModifier =
        when (label) {
            LoadingLabel.Announced -> {
                val description = stringResource(R.string.common_loading)
                modifier.semantics { contentDescription = description }
            }
            LoadingLabel.Decorative -> modifier.clearAndSetSemantics {}
        }
    CircularProgressIndicator(
        modifier = semanticsModifier.size(size.diameter),
        color = MaterialTheme.colorScheme.primary,
        strokeWidth = StrokeWidth,
    )
}
