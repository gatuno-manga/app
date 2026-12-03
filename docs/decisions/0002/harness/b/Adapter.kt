package spike.b

import spike.harness.Candidate
import spike.harness.Op

@JvmInline
value class Id(val value: ULong)

@JvmInline
value class Slug(val value: String)

private fun mkId(value: ULong): Id = Id(value)

private fun idVal(id: Id): ULong = id.value

private fun mkSlug(value: String): Slug = Slug(value)

private fun slugVal(slug: Slug): String = slug.value

/** Candidate b: custom newtype surfaced as a value class. */
object Adapter : Candidate {
    override val label = "b"

    private val ids1k = List(1_000) { mkId(it.toULong()) }
    private val slug = mkSlug("slug-sample")
    private val mixed = NtMixed(mkId(1UL), slug, mkId(2UL))
    private var received = 0L
    private val listener = object : NtListener {
        override fun onIdentifier(id: Id) {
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
