package app.quire.notes.core

import java.io.File
import java.io.FileNotFoundException
import java.io.IOException

/** Where the pixels of an image in a note come from. */
sealed class ImageSource {
    /** A file in the notes folder, by its path relative to the folder. */
    data class Vault(val path: String) : ImageSource()

    /** A file outside the notes folder, by its absolute path. */
    data class Path(val path: String) : ImageSource()

    /** A web image. */
    data class Url(val url: String) : ImageSource()

    /** No file at the path that the note gives. */
    data class Missing(val src: String) : ImageSource()
}

/**
 * Images in notes: where the file of an image is, and the lines that link inserted images.
 * Follows desktop/src/images.rs. Inserted images go to attachments/ in the notes folder.
 */
object Images {
    /** The folder inside the notes folder that takes inserted images. */
    const val ATTACHMENTS = "attachments"

    /** Larger files neither insert nor sync. */
    const val MAX_BYTES = 50L * 1024 * 1024

    /**
     * Where the pixels of [img] in a note in the folder [noteDir] come from. [all] holds the
     * image files of the notes folder. An embed finds its file by the exact path, then by name
     * in the folder of the note, then by name anywhere. A path is relative to the note first,
     * then relative to the notes folder.
     */
    fun source(img: Img, noteDir: String, all: Collection<String>): ImageSource {
        val src = img.src.trim()
        if (src.startsWith("http://") || src.startsWith("https://")) return ImageSource.Url(src)
        if (img.embed) {
            val sorted = all.sorted()
            val want = src.lowercase()
            val name = want.substringAfterLast('/')
            val hit = sorted.find { it.lowercase() == want }
                ?: sorted.find { Md.dir(it) == noteDir && it.lowercase().endsWith(name) }
                ?: sorted.find { it.substringAfterLast('/').lowercase() == name }
            return if (hit != null) ImageSource.Vault(hit) else ImageSource.Missing(src)
        }
        if (src.startsWith("file://")) return ImageSource.Path(src.removePrefix("file://"))
        if (src.startsWith("/")) return ImageSource.Path(src)
        return find(noteDir, src, all.toSet())?.let { ImageSource.Vault(it) } ?: ImageSource.Missing(src)
    }

    /**
     * The image file that the path [src] means in a note in the folder [dir]: relative to the note,
     * as Markdown means it, then relative to the notes folder.
     */
    private fun find(dir: String, src: String, known: Set<String>): String? =
        listOf(dir, "").firstNotNullOfOrNull { base -> Md.resolvePath(base, src)?.takeIf { it in known } }

    /**
     * The text of a note that moves from the folder [from] to [to]. A relative image path that does
     * not find its image from there changes. [all] holds the image files of the notes folder.
     */
    fun moveNote(text: String, from: String, to: String, all: Collection<String>): String {
        val known = all.toSet()
        val out = StringBuilder(text.length)
        var done = 0
        var next = text.indexOf("![")
        while (next >= 0) {
            val at = next
            next = text.indexOf("![", at + 2)
            if (at < done) continue
            val (img, used) = Md.imageAt(text.substring(at).substringBefore('\n')) ?: continue
            val file = if (img.embed) continue else find(from, img.src, known) ?: continue
            if (find(to, img.src, known) == file || Md.inCode(text, at)) continue
            // The alt text and the title stay as they are.
            val start = at + 2 + img.alt.length + 2
            val end = at + used - 1
            val raw = text.substring(start, end)
            val title = if (raw.trimStart().startsWith("<")) -1 else raw.indexOf(" \"")
            out.append(text, done, start).append(Md.linkPath(Md.relative(to, file)))
            done = if (title < 0) end else start + title
        }
        return out.append(text, done, text.length).toString()
    }

    /**
     * The bytes of an image outside the notes folder, at the absolute path [path]. A device such
     * as /dev/zero has no end, and the files in /proc give no size, so only a file with a size
     * counts.
     */
    fun read(path: String): ByteArray {
        val file = File(path)
        if (!file.isFile || file.length() == 0L) throw FileNotFoundException("No image at $path")
        if (file.length() > MAX_BYTES) throw IOException("The image is larger than 50 MB.")
        return file.readBytes()
    }

    /**
     * The text to put at the caret of a note in [noteDir] for the images at [rels]: one
     * `![name](path)` line each, with a line break before and after when the text around the
     * caret needs one. [before] and [after] are the characters around the caret, or null.
     */
    fun linkText(rels: List<String>, noteDir: String, before: Char?, after: Char?): String {
        val lines = rels.map { r ->
            val file = r.substringAfterLast('/')
            val alt = if (file.contains('.')) file.substringBeforeLast('.') else file
            "![" + alt.replace("[", "").replace("]", "") + "](" + Md.linkPath(Md.relative(noteDir, r)) + ")"
        }
        val sb = StringBuilder()
        if (before != null && before != '\n') sb.append('\n')
        sb.append(lines.joinToString("\n"))
        if (after == null || after != '\n') sb.append('\n')
        return sb.toString()
    }

    /**
     * A file name with an image extension for a picked file, from its name or its type. Null
     * when it is no image. The photo picker gives a number as the name, so such a file gets
     * "Image <when>" with [stamp], for example "Image 2026-11-12 13.58.04.png".
     */
    fun nameFor(display: String?, mime: String?, stamp: String = ""): String? {
        val given = display?.trim()?.replace('/', '-')?.ifEmpty { null }
        if (given != null && Md.isImage(given)) {
            val stem = given.substringBeforeLast('.')
            val ext = given.substringAfterLast('.')
            return if (stem.isNotEmpty() && stem.all { it.isDigit() } && stamp.isNotEmpty()) "Image $stamp.$ext" else given
        }
        val name = if (given == null || given.all { it.isDigit() }) (if (stamp.isEmpty()) "image" else "Image $stamp") else given
        val ext = when (mime?.lowercase()) {
            "image/png" -> "png"
            "image/jpeg", "image/jpg" -> "jpg"
            "image/gif" -> "gif"
            "image/webp" -> "webp"
            "image/bmp", "image/x-ms-bmp" -> "bmp"
            "image/svg+xml" -> "svg"
            "image/avif" -> "avif"
            else -> return null
        }
        return "$name.$ext"
    }
}
