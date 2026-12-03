package spike.harness

/** One benchmarked operation and how many calls of it make up a run. */
enum class Op(val calls: Int) {
    ECHO_ID(100_000),
    ECHO_SLUG(100_000),
    ECHO_OPT(100_000),
    ECHO_MIXED(100_000),
    LOOKUP(100_000),
    ECHO_IDS_1K(1_000),
    IDS_1K(1_000),
    IDS_100K(100),
    BOOKS_100X10(200),
    PAGE_100X10(200),
    EMIT_1K(1_000),
}

/** One way to carry a newtype across the boundary; each adapter implements every op the same way. */
interface Candidate {
    val label: String

    /** Runs `calls` iterations of `op` and returns a checksum so the JIT cannot drop the work. */
    fun run(op: Op, calls: Int): Long
}

private const val WARMUP_CALLS = 10_000
private const val RUNS = 30

private fun percentile(sorted: List<Double>, fraction: Double): Double =
    sorted[((sorted.size - 1) * fraction).toInt()]

/**
 * Prints `label,op,median_ns_per_call,p99_ns_per_call` rows as CSV. With [RUNS] = 30 the "p99" is the
 * second-largest run, so treat it as a worst-case indicator. Warmup is one chunk of
 * `min(calls, 10k)` calls, then 10k more calls in chunks of that size: about 20k calls for the scalar
 * shapes, about 10k plus one chunk for the others.
 */
fun bench(candidate: Candidate) {
    for (op in Op.values()) {
        candidate.run(op, minOf(op.calls, WARMUP_CALLS))
        repeat(WARMUP_CALLS / minOf(op.calls, WARMUP_CALLS)) { candidate.run(op, minOf(op.calls, WARMUP_CALLS)) }
        val perCall = ArrayList<Double>()
        repeat(RUNS) {
            val start = System.nanoTime()
            candidate.run(op, op.calls)
            perCall += (System.nanoTime() - start).toDouble() / op.calls
        }
        perCall.sort()
        println("${candidate.label},${op.name},%.1f,%.1f".format(percentile(perCall, 0.5), percentile(perCall, 0.99)))
    }
}
