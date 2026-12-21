package com.gatuno.designsystem.components.atoms

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private const val TAG = "subject"

@RunWith(RobolectricTestRunner::class)
class FeedbackAtomsTest {
    @get:Rule
    val rule = createComposeRule()

    private fun show(content: @Composable () -> Unit) =
        rule.setContent { GatunoTheme(ThemeChoice.Light, false) { content() } }

    private fun size(
        size: LoadingSize,
        dp: Int,
    ) {
        show { LoadingIndicator(size, Modifier.testTag(TAG)) }
        rule.onNodeWithTag(TAG).assertWidthIsEqualTo(dp.dp).assertHeightIsEqualTo(dp.dp)
    }

    @Test
    fun small_is_20dp() = size(LoadingSize.Small, 20)

    @Test
    fun medium_is_24dp() = size(LoadingSize.Medium, 24)

    @Test
    fun large_is_40dp() = size(LoadingSize.Large, 40)

    @Test
    fun announced_indicator_is_described_as_loading() {
        show { LoadingIndicator(LoadingSize.Medium, Modifier.testTag(TAG)) }
        rule.onNodeWithTag(TAG).assert(
            SemanticsMatcher.expectValue(
                SemanticsProperties.ContentDescription,
                listOf(stringRes(R.string.common_loading)),
            ),
        )
    }

    @Test
    fun decorative_indicator_has_no_description() {
        show { LoadingIndicator(LoadingSize.Medium, Modifier.testTag(TAG), LoadingLabel.Decorative) }
        rule.onNodeWithTag(TAG).assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.ContentDescription))
    }

    @Test
    fun skeleton_block_has_its_size_and_no_semantics() {
        show { SkeletonBlock(100.dp, 150.dp, Modifier.testTag(TAG)) }
        rule
            .onNodeWithTag(TAG)
            .assertWidthIsEqualTo(100.dp)
            .assertHeightIsEqualTo(150.dp)
            .assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.ContentDescription))
    }

    @Test
    fun skeleton_text_line_defaults_to_160_by_16_dp() {
        show { SkeletonTextLine(Modifier.testTag(TAG)) }
        // The 4 dp margin above and below sits inside the node's bounds.
        rule.onNodeWithTag(TAG).assertWidthIsEqualTo(160.dp).assertHeightIsEqualTo(24.dp)
    }
}
