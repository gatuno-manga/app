package com.gatuno.core.device

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.R
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The texts of the sheet in both languages (`LOCK-C13`). */
@RunWith(RobolectricTestRunner::class)
class PromptTextsTest {
    private fun texts(): List<String> {
        val context = ApplicationProvider.getApplicationContext<Context>()
        return listOf(
            R.string.device_prompt_title,
            R.string.device_prompt_reason,
            R.string.device_prompt_hint,
            R.string.device_prompt_hint_with_credential,
            R.string.device_prompt_cancel,
        ).map(context::getString)
    }

    @Test
    @Config(qualifiers = "en")
    fun theSheetIsInEnglish() =
        assertEquals(
            listOf(
                "App lock",
                "Confirm it's you to continue",
                "Use your fingerprint or face",
                "Use your fingerprint, face or device PIN",
                "Cancel",
            ),
            texts(),
        )

    @Test
    @Config(qualifiers = "pt")
    fun theSheetIsInPortuguese() =
        assertEquals(
            listOf(
                "Bloqueio do app",
                "Confirme que é você para continuar",
                "Use sua digital ou rosto",
                "Use sua digital, rosto ou PIN do aparelho",
                "Cancelar",
            ),
            texts(),
        )
}
