package com.gatuno.features.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderScanGroup
import com.gatuno.core.ids.LinkTarget
import com.gatuno.designsystem.components.ListIcons
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.gatunoColors

internal const val CREDITS_TAG = "reader-credits"

/** The key of the item under the pages of an image chapter. */
internal const val CREDITS_KEY = "credits"

/** The widest the credits are under pages, as the tablet frames draw them. */
private val MaxWidth = 512.dp

/** The height of the bottom bar and the pill over it, and what each whole step of the font scale adds. */
private val RoomBelow = 96.dp
private val RoomForText = 48.dp

/** Between two rows of groups, also where large text fills their targets. */
private val RowGap = 4.dp

private val TouchTarget = 48.dp
private val LinkIconSize = 14.dp
private val ChipPadding = 8.dp

/** What is drawn after the end of [chapter]: its credits, or nothing when it names no group (`READ-C32`). */
internal fun creditsOf(chapter: ReaderChapter): (@Composable () -> Unit)? =
    chapter.takeIf { it.scanGroups.isNotEmpty() }?.let { { CreditsPanel(it) } }

/**
 * The credits at the end of a chapter (`App/Organism/Leitor/Fim do capítulo`, its groups only). A
 * group with a link opens it outside the app, as a link of a text does; one without is plain text.
 */
@Composable
internal fun CreditsPanel(
    chapter: ReaderChapter,
    modifier: Modifier = Modifier,
) {
    val groups = chapter.scanGroups
    val spoken = pluralStringResource(R.plurals.reader_credits_heading, groups.size, groups.size)
    Column(
        modifier.fillMaxWidth().testTag(CREDITS_TAG).padding(vertical = GatunoSpacing.x2l),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        Text(
            stringResource(R.string.reader_credits_title),
            Modifier.semantics {
                heading()
                contentDescription = spoken
            },
            style = MaterialTheme.typography.labelMedium,
            color = gatunoColors().textMuted,
        )
        FlowRow(horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md)) {
            groups.forEach { Group(it) }
        }
    }
}

/**
 * The credits after the last page. They are as wide as the screen allows whatever the zoom, and
 * leave room for the bottom bar, which can be over them at the end. [onHeight] is told their height.
 */
internal fun LazyListScope.creditsUnderPages(
    chapter: ReaderChapter,
    onHeight: (Int) -> Unit,
) {
    val credits = creditsOf(chapter) ?: return
    item(CREDITS_KEY) {
        val larger = (LocalDensity.current.fontScale - 1f).coerceAtLeast(0f)
        Box(
            Modifier
                .fillMaxWidth()
                .onSizeChanged { onHeight(it.height) }
                .windowInsetsPadding(barInsets().only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal))
                .padding(bottom = RoomBelow + RoomForText * larger)
                .padding(horizontal = GatunoSpacing.x2l),
            Alignment.TopCenter,
        ) {
            Box(Modifier.widthIn(max = MaxWidth)) { credits() }
        }
    }
}

/** `App/Atom/Leitor/Grupo de tradução`: a pill in a target of 48 dp. */
@Composable
private fun Group(group: ReaderScanGroup) {
    val link = group.link
    val action = if (link == null) Modifier else opens(group.name, link)
    val shape = RoundedCornerShape(GatunoRadius.pill)
    Box(
        Modifier
            .clip(shape)
            .then(action)
            .heightIn(min = TouchTarget)
            .padding(vertical = RowGap),
        contentAlignment = Alignment.Center,
    ) {
        Pill(group, shape)
    }
}

@Composable
private fun Pill(
    group: ReaderScanGroup,
    shape: Shape,
) {
    Row(
        Modifier
            .background(MaterialTheme.colorScheme.surface, shape)
            .border(1.dp, MaterialTheme.colorScheme.outlineVariant, shape)
            .padding(horizontal = GatunoSpacing.lg, vertical = ChipPadding),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(group.name, Modifier.weight(1f, fill = false), style = MaterialTheme.typography.labelLarge)
        if (group.link != null) {
            Icon(ListIcons.Source, null, Modifier.size(LinkIconSize), MaterialTheme.colorScheme.primary)
        }
    }
}

@Composable
private fun opens(
    name: String,
    link: LinkTarget,
): Modifier {
    val context = LocalContext.current
    val label = stringResource(R.string.reader_credits_link, name)
    return Modifier
        .clickable(role = Role.Button) { openLink(context, link) }
        .semantics(mergeDescendants = true) { contentDescription = label }
}
