package com.gatuno.designsystem.image

import com.gatuno.core.ffi.BookId
import com.gatuno.core.ffi.ImageResource

/** The cover every image test asks for. */
internal val COVER = ImageResource.Cover(BookId("0190a6c5-6f2a-7d3b-9c44-2f3a1b5e7d10"), "/covers/one.jpg")

/**
 * An [ImagePaths] that answers its calls with [answers], in order: each one answers a path,
 * throws, or suspends. A call past the last answer fails. [asked] lists what was asked.
 */
internal class ScriptedImagePaths(
    private vararg val answers: suspend () -> String,
) : ImagePaths {
    val asked = mutableListOf<ImageResource>()

    override suspend fun path(resource: ImageResource): String {
        asked += resource
        check(asked.size <= answers.size) { "path was asked ${asked.size} times, ${answers.size} expected" }
        return answers[asked.size - 1]()
    }
}
