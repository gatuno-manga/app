package com.gatuno.app

import androidx.core.content.FileProvider

/**
 * `FileProvider` keeps the directories of an authority in a static map for the life of the
 * process. Robolectric gives every test a new data directory in one process, so a test that
 * builds a URI forgets the map first; on a device the directories never change.
 */
fun forgetFileProviderDirectories() {
    val cache =
        FileProvider::class.java
            .getDeclaredField("sCache")
            .apply { isAccessible = true }
            .get(null)
    synchronized(cache) { (cache as MutableMap<*, *>).clear() }
}
