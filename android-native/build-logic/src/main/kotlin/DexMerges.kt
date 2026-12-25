import com.android.build.gradle.internal.tasks.DexMergingTask
import org.gradle.api.Project
import org.gradle.api.services.BuildService
import org.gradle.api.services.BuildServiceParameters
import org.gradle.kotlin.dsl.registerIfAbsent
import org.gradle.kotlin.dsl.withType

/** Dex merges that may run at once, over every module of the build. */
private const val DEX_MERGES_AT_ONCE = 2

/** Holds nothing: Gradle counts the tasks that use it, which is what bounds them. */
internal abstract class DexMergeSlots : BuildService<BuildServiceParameters.None>

/**
 * Lets two dex merges run at once instead of one per core (#680). Every module with instrumented
 * tests merges the dex files of its own test APK, all in the one heap of Gradle: a machine with
 * many cores starts them together and D8 runs out of memory. A larger heap only moves the number
 * of cores that breaks it (4 GB still failed with 32), and with the 2 GB of `gradle.properties`
 * more than two at once are slower, because the time goes to garbage collection. Only the merges
 * are bounded; every other task keeps the workers of the machine.
 */
internal fun Project.limitDexMerges() {
    val slots =
        gradle.sharedServices.registerIfAbsent("dexMergeSlots", DexMergeSlots::class) {
            maxParallelUsages.set(DEX_MERGES_AT_ONCE)
        }
    tasks.withType<DexMergingTask>().configureEach { usesService(slots) }
}
