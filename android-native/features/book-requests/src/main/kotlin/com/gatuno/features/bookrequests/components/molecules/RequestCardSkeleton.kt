package com.gatuno.features.bookrequests.components.molecules

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.gatuno.designsystem.components.atoms.SkeletonTextLine

// How much of the card the line of each part takes.
private const val TITLE_SHARE = 0.64f
private const val ADDRESS_SHARE = 0.88f
private const val REASON_SHARE = 0.76f
private const val DATE_SHARE = 0.52f
private val Lines = listOf(TITLE_SHARE, ADDRESS_SHARE, REASON_SHARE, DATE_SHARE)

/** `App/Molecule/Solicitação/Cartão de esqueleto`: the place of a card while the requests load. */
@Composable
internal fun RequestCardSkeleton(modifier: Modifier = Modifier) {
    CardFrame(modifier) {
        Lines.forEach { share ->
            Box(Modifier.fillMaxWidth(share)) { SkeletonTextLine(Modifier.fillMaxWidth()) }
        }
    }
}
