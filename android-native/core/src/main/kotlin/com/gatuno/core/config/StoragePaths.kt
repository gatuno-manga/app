package com.gatuno.core.config

import java.io.File

/**
 * Every path the shell hands to Rust, built from one root. The root is credential-encrypted
 * storage that backup skips (`Context.noBackupFilesDir`), never device-protected storage, so
 * every path is readable after the first unlock while the screen is locked.
 *
 * Each wiped root has its trash as a sibling, so a rename between them stays on one
 * filesystem. The bootstrap directory and the settings file sit outside every wiped root.
 * Nothing is created here: Rust does it.
 */
data class StoragePaths(
    val bootstrapDir: BootstrapDir,
    val settingsFile: SettingsFile,
    val storeDir: StoreDir,
    val coverDir: CoverDir,
    val pageCacheDir: PageCacheDir,
    val downloadDir: DownloadDir,
    val logDir: LogDir,
    val storeTrash: TrashDir,
    val coverTrash: TrashDir,
    val pageCacheTrash: TrashDir,
    val downloadTrash: TrashDir,
    val logTrash: TrashDir,
) {
    /** The five wiped roots, each with its trash. */
    val wipedRoots: List<Pair<String, String>>
        get() =
            listOf(
                storeDir.value to storeTrash.value,
                coverDir.value to coverTrash.value,
                pageCacheDir.value to pageCacheTrash.value,
                downloadDir.value to downloadTrash.value,
                logDir.value to logTrash.value,
            )

    companion object {
        private const val APP_DIRECTORY = "gatuno"

        /** Builds the paths under [noBackupFilesDir]. */
        fun under(noBackupFilesDir: File): StoragePaths {
            val root = File(noBackupFilesDir, APP_DIRECTORY)

            fun path(name: String) = File(root, name).path

            return StoragePaths(
                bootstrapDir = BootstrapDir(path("boot")),
                settingsFile = SettingsFile(path("settings/settings.json")),
                storeDir = StoreDir(path("store")),
                coverDir = CoverDir(path("covers")),
                pageCacheDir = PageCacheDir(path("pages")),
                downloadDir = DownloadDir(path("downloads")),
                logDir = LogDir(path("logs")),
                storeTrash = TrashDir(path("store.trash")),
                coverTrash = TrashDir(path("covers.trash")),
                pageCacheTrash = TrashDir(path("pages.trash")),
                downloadTrash = TrashDir(path("downloads.trash")),
                logTrash = TrashDir(path("logs.trash")),
            )
        }
    }
}
