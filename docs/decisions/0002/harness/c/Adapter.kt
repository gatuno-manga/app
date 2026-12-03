package spike.c

import spike.harness.Candidate
import spike.harness.Op


private fun mkId(value: ULong): RecId = RecId(value)

private fun idVal(id: RecId): ULong = id.value

private fun mkSlug(value: String): RecSlug = RecSlug(value)

private fun slugVal(slug: RecSlug): String = slug.value

/** Candidate c: newtype as a record. */
object Adapter : Candidate {
    override val label = "c"

    private val ids1k = List(1_000) { mkId(it.toULong()) }
    private val slug = mkSlug("slug-sample")
    private val mixed = RecMixed(mkId(1UL), slug, mkId(2UL))
    private var received = 0L
    private val listener = object : RecListener {
        override fun onIdentifier(id: RecId) {
            received += idVal(id).toLong()
        }
    }

    override fun run(op: Op, calls: Int): Long {
        var sum = 0L
        when (op) {
            Op.ECHO_ID -> for (index in 0 until calls) sum += idVal(recEchoId(mkId(index.toULong()))).toLong()
            Op.ECHO_SLUG -> for (index in 0 until calls) sum += slugVal(recEchoSlug(slug)).length
            Op.ECHO_OPT -> for (index in 0 until calls) sum += recEchoOpt(mkId(index.toULong()))?.let { idVal(it).toLong() } ?: 0L
            Op.ECHO_MIXED -> for (index in 0 until calls) sum += idVal(recEchoMixed(mixed).identifier).toLong()
            Op.LOOKUP -> for (index in 0 until calls) sum += idVal(recLookup(mkId((index + 1).toULong()))).toLong()
            Op.ECHO_IDS_1K -> for (index in 0 until calls) sum += recEchoIds(ids1k).size
            Op.IDS_1K -> for (index in 0 until calls) sum += recIds(1_000u).size
            Op.IDS_100K -> for (index in 0 until calls) sum += recIds(100_000u).size
            Op.BOOKS_100X10 -> for (index in 0 until calls) sum += recBooks(100u, 10u).size
            Op.PAGE_100X10 -> for (index in 0 until calls) sum += recPage(100u, 10u).items.size
            Op.EMIT_1K -> for (index in 0 until calls) { received = 0L; recEmit(listener, 1_000u); sum += received }
        }
        return sum
    }
}
