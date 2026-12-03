package fixtures

fun depthThree(items: List<Int>): Int {
    var total = 0
    for (item in items) {
        if (item > 0) {
            if (item > 1) {
                total += item
            }
        }
    }
    return total
}
