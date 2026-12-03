package fixtures

fun depthTwo(first: Int?, second: Int): Int {
    if (first != null) {
        if (second > 0) {
            return second
        }
    }
    return 0
}
