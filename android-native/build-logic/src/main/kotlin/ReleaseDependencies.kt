import org.gradle.api.DefaultTask
import org.gradle.api.Project
import org.gradle.api.artifacts.component.ModuleComponentIdentifier
import org.gradle.api.artifacts.result.ResolvedComponentResult
import org.gradle.api.artifacts.result.ResolvedDependencyResult
import org.gradle.api.attributes.Category
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.OutputFile
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.kotlin.dsl.register
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.w3c.dom.Element

/**
 * Lists the Maven modules the release build puts in the APK, and their POMs (with the parents they
 * inherit from), for `tool/licences.py`, which reads the licence of each from its POM (#894).
 */
abstract class ReleaseDependenciesTask : DefaultTask() {
    /** `group:name:version` of each module. */
    @get:Input
    abstract val modules: ListProperty<String>

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val poms: ConfigurableFileCollection

    /** One line for each: `module <coordinates>` or `pom <path>`. */
    @get:OutputFile
    abstract val list: RegularFileProperty

    @TaskAction
    fun write() {
        val lines = modules.get().map { "module $it" } + poms.files.map { "pom ${it.absolutePath}" }
        list.get().asFile.writeText(lines.joinToString("\n", postfix = "\n"))
    }
}

/** Resolves only the metadata of the dependencies: it builds no module and downloads no library. */
internal fun Project.registerReleaseDependencies() {
    tasks.register<ReleaseDependenciesTask>("releaseDependencies") {
        group = "verification"
        description = "Lists the modules of the release runtime classpath and their POMs."
        val root = configurations.getByName("releaseRuntimeClasspath").incoming.resolutionResult.rootComponent
        modules.set(root.map(::shippedModules))
        poms.from(modules.map { withParents(it) })
        list.set(layout.buildDirectory.file("licences/release-dependencies.txt"))
    }
}

/** Every external module but the platforms and the modules that only point at another one, which ship nothing. */
private fun shippedModules(root: ResolvedComponentResult): List<String> {
    val seen = linkedSetOf(root)
    val queue = ArrayDeque(seen)
    while (queue.isNotEmpty()) {
        val found = queue.removeFirst().dependencies.filterIsInstance<ResolvedDependencyResult>().map { it.selected }
        queue += found.filter(seen::add)
    }
    return seen.filter { it.id is ModuleComponentIdentifier && it.ships() }.map { "${it.id}" }.sorted()
}

private fun ResolvedComponentResult.ships(): Boolean =
    variants.any { variant ->
        val category = variant.attributes.keySet().firstOrNull { it.name == Category.CATEGORY_ATTRIBUTE.name }
        val kind = category?.let { "${variant.attributes.getAttribute(it)}" }
        !variant.externalVariant.isPresent && kind != Category.REGULAR_PLATFORM && kind != Category.ENFORCED_PLATFORM
    }

/** The POMs of [modules], then those of their parents, until no POM names a new one. */
private fun Project.withParents(modules: List<String>): Set<File> {
    val asked = modules.toMutableSet()
    val poms = linkedSetOf<File>()
    var next: Collection<String> = modules
    while (next.isNotEmpty()) {
        val notations = next.map { dependencies.create("$it@pom") }.toTypedArray()
        val found = configurations.detachedConfiguration(*notations).apply { isTransitive = false }.files
        poms += found
        next = found.mapNotNull(::parentOf).filter(asked::add)
    }
    return poms
}

private fun parentOf(pom: File): String? {
    val project = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(pom).documentElement
    val parent = project.child("parent") ?: return null
    return listOf("groupId", "artifactId", "version").joinToString(":") { parent.child(it)?.textContent?.trim().orEmpty() }
}

private fun Element.child(name: String): Element? =
    (0 until childNodes.length).map(childNodes::item).filterIsInstance<Element>().firstOrNull { it.tagName == name }
