package com.gatuno.featureapi.screen

import androidx.lifecycle.SavedStateHandle
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.route.Route
import kotlinx.serialization.Serializable
import kotlinx.serialization.serializer
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** A saved state that holds [route] field by field, as the one of a back-stack entry does. */
internal inline fun <reified R : Route> savedStateOf(route: R): SavedStateHandle =
    SavedStateHandle().apply { writeRoute(serializer<R>(), route) }

private enum class Shelf { Reading, Finished }

/** One field of each kind a route may have: a primitive, a string, a nullable and an enum. */
@Serializable
private data class EveryKindRoute(
    val page: Int,
    val offset: Long,
    val title: String,
    val note: String?,
    val shelf: Shelf,
    val zoomed: Boolean = false,
) : Route

@RunWith(RobolectricTestRunner::class)
class ScreenInputsTest {
    private val route =
        EveryKindRoute(page = 7, offset = 1L shl 40, title = "a b/c?d", note = null, shelf = Shelf.Finished)

    @Test
    fun `a route of every field kind is read back as it was written`() {
        assertEquals(route, screenInputsOf(route).current)
    }

    @Test
    fun `a route with no field is read back`() {
        assertEquals(HomeRoute, screenInputsOf(HomeRoute).current)
    }

    @Test
    fun `replaced inputs are the current ones and the ones the saved state holds`() {
        val saved = savedStateOf(route)
        val inputs = saved.screenInputs<EveryKindRoute>()
        val next = route.copy(page = 8, note = "seen", shelf = Shelf.Reading, zoomed = true)

        inputs.replace(next)

        assertEquals(next, inputs.current)
        assertEquals(next, saved.screenInputs<EveryKindRoute>().current)
    }

    @Test
    fun `a replaced nullable field is saved as absent`() {
        val saved = savedStateOf(route.copy(note = "seen"))

        saved.screenInputs<EveryKindRoute>().replace(route)

        assertEquals(null, saved.screenInputs<EveryKindRoute>().current.note)
    }
}
