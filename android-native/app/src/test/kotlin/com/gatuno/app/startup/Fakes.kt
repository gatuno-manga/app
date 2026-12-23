package com.gatuno.app.startup

import com.gatuno.app.logs.LogExport
import com.gatuno.app.logs.LogExportOutcome
import com.gatuno.core.start.CoreInit
import kotlinx.coroutines.CompletableDeferred

/**
 * The accessor as the contract gives it: every call waits for the answer of the current
 * attempt, and only [retry] starts the next one. A test completes an attempt with [answer].
 */
internal class FakeCoreStart : CoreStart {
    private val attempts = mutableListOf(CompletableDeferred<CoreInit>())
    var calls = 0
        private set
    var retries = 0
        private set

    override suspend fun awaitCore(): CoreInit {
        calls += 1
        return attempts.last().await()
    }

    override fun retry() {
        retries += 1
        attempts += CompletableDeferred<CoreInit>()
    }

    /** Ends the current attempt with [init]. */
    fun answer(init: CoreInit) {
        attempts.last().complete(init)
    }
}

/** A log export that counts its calls and answers [outcome]. */
internal class FakeLogExport(
    var outcome: LogExportOutcome = LogExportOutcome.Started,
) : LogExport {
    var calls = 0
        private set

    override suspend fun export(): LogExportOutcome {
        calls += 1
        return outcome
    }
}

/** A cleaner that counts its calls and answers [outcome]. */
internal class FakeAppDataCleaner(
    var outcome: ClearOutcome = ClearOutcome.Accepted,
) : AppDataCleaner {
    var calls = 0
        private set

    override fun clear(): ClearOutcome {
        calls += 1
        return outcome
    }
}
