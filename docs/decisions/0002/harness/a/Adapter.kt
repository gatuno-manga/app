package spike.a

import spike.harness.Candidate
import spike.harness.Op


private fun mkId(value: ULong): ULong = value

private fun idVal(id: ULong): ULong = id

private fun mkSlug(value: String): String = value

private fun slugVal(slug: String): String = slug

/** Candidate a: custom newtype surfaced as the Kotlin primitive. */
object Adapter : Candidate {
    override val label = "a"

    private val ids1k = List(1_000) { mkId(it.toULong()) }
    private val slug = mkSlug("slug-sample")
    private val mixed = NtMixed(mkId(1UL), slug, mkId(2UL))
    private var received = 0L
    private val listener = object : NtListener {
        override fun onIdentifier(id: ULong) {
            received += idVal(id).toLong()
        }
    }

    override fun run(op: Op, calls: Int): Long {
        var sum = 0L
        when (op) {
            Op.ECHO_ID -> for (index in 0 until calls) sum += idVal(ntEchoId(mkId(index.toULong()))).toLong()
            Op.ECHO_SLUG -> for (index in 0 until calls) sum += slugVal(ntEchoSlug(slug)).length
            Op.ECHO_OPT -> for (index in 0 until calls) sum += ntEchoOpt(mkId(index.toULong()))?.let { idVal(it).toLong() } ?: 0L
            Op.ECHO_MIXED -> for (index in 0 until calls) sum += idVal(ntEchoMixed(mixed).identifier).toLong()
            Op.LOOKUP -> for (index in 0 until calls) sum += idVal(ntLookup(mkId((index + 1).toULong()))).toLong()
            Op.ECHO_IDS_1K -> for (index in 0 until calls) sum += ntEchoIds(ids1k).size
            Op.IDS_1K -> for (index in 0 until calls) sum += ntIds(1_000u).size
            Op.IDS_100K -> for (index in 0 until calls) sum += ntIds(100_000u).size
            Op.BOOKS_100X10 -> for (index in 0 until calls) sum += ntBooks(100u, 10u).size
            Op.PAGE_100X10 -> for (index in 0 until calls) sum += ntPage(100u, 10u).items.size
            Op.EMIT_1K -> for (index in 0 until calls) { received = 0L; ntEmit(listener, 1_000u); sum += received }
        }
        return sum
    }
}
