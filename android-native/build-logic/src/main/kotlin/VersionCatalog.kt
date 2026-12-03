import org.gradle.api.Project
import org.gradle.api.artifacts.VersionCatalogsExtension

/** Looks a library up in the shared `libs` catalog from a convention plugin. */
internal fun Project.versionCatalog(alias: String) =
    extensions.getByType(VersionCatalogsExtension::class.java).named("libs").findLibrary(alias).get()

/** Looks a version up in the shared `libs` catalog from a convention plugin. */
internal fun Project.versionString(alias: String): String =
    extensions.getByType(VersionCatalogsExtension::class.java).named("libs").findVersion(alias).get().requiredVersion
