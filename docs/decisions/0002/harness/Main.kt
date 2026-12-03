package spike.harness

/** Entry point: `Main <a|b|c|d>` runs the benchmark for one candidate and prints CSV rows. */
fun main(args: Array<String>) {
    val name = args.firstOrNull() ?: error("usage: Main <a|b|c|d>")
    // Reflection keeps each candidate's classes out of the others' compile.
    val adapter = Class.forName("spike.$name.Adapter").getField("INSTANCE").get(null)
    bench(adapter as Candidate)
}
