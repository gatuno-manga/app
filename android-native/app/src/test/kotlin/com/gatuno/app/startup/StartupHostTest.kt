package com.gatuno.app.startup

import androidx.compose.material3.Text
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.gatuno.app.ComposeHostRule
import com.gatuno.app.R
import com.gatuno.app.logs.LogExportOutcome
import com.gatuno.core.ffi.InitException
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private const val APP = "the app"

/** The start of the Activity over a fake accessor: splash, then the app or the init-error screen. */
@RunWith(RobolectricTestRunner::class)
class StartupHostTest {
    @get:Rule(order = 0)
    val host = ComposeHostRule()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    private val start = FakeCoreStart()
    private val logs = FakeLogExport()
    private val cleaner = FakeAppDataCleaner()
    private val startup = Startup(start, logs, cleaner)
    private val shown = mutableListOf<Any>()

    private fun show() =
        rule.setContent {
            StartupHost(startup) { core ->
                shown += core
                Text(APP)
            }
        }

    private fun failWith(error: InitException = InitException.StorageUnavailable()) {
        show()
        start.answer(CoreInit.Failed(error))
        rule.waitForIdle()
    }

    private fun text(id: Int) = rule.onNodeWithText(stringRes(id))

    private val title get() = text(R.string.app_init_error_title)
    private val export get() = text(R.string.app_init_error_export_logs)
    private val retry get() = text(R.string.app_init_error_retry)
    private val clear get() = text(R.string.app_init_error_clear_data)
    private val confirm get() = text(R.string.app_init_error_clear_confirm)
    private val cancel get() = text(DesignR.string.common_cancel)

    @Test
    fun nothing_is_drawn_while_the_accessor_has_not_answered() {
        show()
        rule.waitForIdle()

        assertEquals(StartupState.Starting, startup.state)
        rule.onNodeWithText(APP).assertDoesNotExist()
        title.assertDoesNotExist()
        // The system splash is all there is: the content has no node of its own.
        assertEquals(
            0,
            rule
                .onNode(isRoot())
                .fetchSemanticsNode()
                .children.size,
        )
    }

    @Test
    fun the_app_is_shown_over_the_core_the_accessor_answers() {
        val core = FakeCore()
        show()

        start.answer(CoreInit.Ready(core))

        rule.onNodeWithText(APP).assertIsDisplayed()
        assertEquals(listOf<Any>(core), shown.distinct())
        title.assertDoesNotExist()
    }

    @Test
    fun `the init error screen has the title and the explanation of the frame`() {
        failWith()

        rule.onNodeWithText("Could not start Gatuno").assertIsDisplayed()
        rule
            .onNodeWithText(
                "The app ran into a problem opening the data on this device. " +
                    "You can try again or export the logs.",
            ).assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "pt")
    fun `the title and the explanation of the init error screen are the frame's in Portuguese`() {
        failWith()

        rule.onNodeWithText("Não foi possível iniciar o Gatuno").assertIsDisplayed()
        rule
            .onNodeWithText(
                "O app encontrou um problema ao abrir os dados deste aparelho. " +
                    "Você pode tentar novamente ou exportar os logs.",
            ).assertIsDisplayed()
    }

    @Test
    fun a_failed_init_shows_the_init_error_screen_and_not_the_app() {
        failWith(InitException.MigrationFailed())

        title.assertIsDisplayed().assert(SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading))
        text(R.string.app_init_error_migration_failed).assertIsDisplayed()
        rule.onNodeWithText(APP).assertDoesNotExist()
    }

    @Test
    fun the_actions_are_retry_then_the_log_export_then_clear_app_data() {
        failWith()

        val actions =
            rule
                .onAllNodes(hasClickAction())
                .fetchSemanticsNodes()
                .sortedBy { it.boundsInRoot.top }
                .map { node ->
                    node.config
                        .getOrNull(SemanticsProperties.Text)
                        .orEmpty()
                        .joinToString { it.text }
                }
        assertEquals(
            listOf(
                stringRes(R.string.app_init_error_retry),
                stringRes(R.string.app_init_error_export_logs),
                stringRes(R.string.app_init_error_clear_data),
            ),
            actions,
        )
    }

    @Test
    fun a_failed_init_is_not_tried_again_until_retry_is_clicked() {
        failWith()
        rule.waitForIdle()

        assertEquals(0, start.retries)
        assertEquals(1, start.calls)
    }

    @Test
    fun retry_asks_the_accessor_again_and_shows_the_app_when_it_passes() {
        failWith()

        retry.performClick()
        rule.waitForIdle()
        assertEquals(1, start.retries)
        assertEquals(StartupState.Failed(startupError(), InitErrorBusy.Retrying), startup.state)
        export.assertIsNotEnabled()
        retry.assertIsNotEnabled()
        clear.assertIsNotEnabled()

        start.answer(CoreInit.Ready(FakeCore()))
        rule.onNodeWithText(APP).assertIsDisplayed()
        title.assertDoesNotExist()
    }

    @Test
    fun retry_that_fails_again_shows_the_new_cause() {
        failWith(InitException.StorageUnavailable())

        retry.performClick()
        start.answer(CoreInit.Failed(InitException.NetworkUnavailable()))

        text(R.string.app_init_error_network_unavailable).assertIsDisplayed()
        text(R.string.app_init_error_storage_unavailable).assertDoesNotExist()
        retry.assertIsEnabled()
    }

    @Test
    fun the_export_needs_no_core_and_says_nothing_when_the_share_sheet_opens() {
        failWith()

        export.performClick()
        rule.waitForIdle()

        assertEquals(1, logs.calls)
        assertNull(startup.notice)
    }

    @Test
    fun the_export_tells_the_user_when_no_app_can_receive_the_files() {
        logs.outcome = LogExportOutcome.NoReceiver
        failWith()

        export.performClick()

        text(R.string.app_init_error_notice_no_receiver).assertIsDisplayed()
    }

    @Test
    fun the_export_tells_the_user_when_there_is_no_log_file_or_a_file_is_refused() {
        logs.outcome = LogExportOutcome.NoLogFiles
        failWith()
        export.performClick()
        text(R.string.app_init_error_notice_no_log_files).assertIsDisplayed()

        logs.outcome = LogExportOutcome.Refused
        export.performClick()
        text(R.string.app_init_error_notice_export_failed).assertIsDisplayed()
        text(R.string.app_init_error_notice_no_log_files).assertDoesNotExist()
    }

    @Test
    fun clear_app_data_asks_first_and_lists_what_is_lost() {
        failWith()

        clear.performClick()

        text(R.string.app_init_error_clear_title).assertIsDisplayed()
        lost(R.string.app_init_error_clear_lost_downloads).assertIsDisplayed()
        lost(R.string.app_init_error_clear_lost_progress).assertIsDisplayed()
        lost(R.string.app_init_error_clear_lost_lock).assertIsDisplayed()
        lost(R.string.app_init_error_clear_lost_session).assertIsDisplayed()
        assertEquals(0, cleaner.calls)
    }

    @Test
    fun cancel_returns_to_the_error_screen_with_nothing_changed() {
        failWith()
        val before = startup.state
        clear.performClick()

        cancel.performClick()

        text(R.string.app_init_error_clear_title).assertDoesNotExist()
        title.assertIsDisplayed()
        assertEquals(0, cleaner.calls)
        assertEquals(before, startup.state)
        assertEquals(0, start.retries)
        clear.assertIsEnabled()
    }

    @Test
    fun only_the_confirm_button_clears_the_data() {
        failWith()
        clear.performClick()

        confirm.performClick()
        rule.waitForIdle()

        assertEquals(1, cleaner.calls)
        text(R.string.app_init_error_clear_title).assertDoesNotExist()
        assertEquals(StartupState.Failed(startupError(), InitErrorBusy.Clearing), startup.state)
        export.assertIsNotEnabled()
        retry.assertIsNotEnabled()
    }

    @Test
    fun a_refused_clear_returns_to_the_error_screen_and_tells_the_user() {
        cleaner.outcome = ClearOutcome.Refused
        failWith()
        clear.performClick()

        confirm.performClick()

        text(R.string.app_init_error_notice_clear_failed).assertIsDisplayed()
        retry.assertIsEnabled()
        clear.assertIsEnabled()
    }

    private fun startupError(): InitException = (startup.state as StartupState.Failed).error

    /** A line of the list of what is lost. */
    private fun lost(id: Int) = rule.onNodeWithText("\u2022 ${stringRes(id)}")
}
