package com.gatuno.app.trust

/** The process whose trust [CaChangeRestart] watches, as it acts on it. */
internal interface TrustingProcess {
    /** The CAs of the device now, as [deviceCas] names them. */
    fun cas(): Set<String>

    /** Leaves the system what is to go on in the next process. */
    suspend fun beforeEnd()

    /** Ends this process. */
    fun end()
}
