package app.quire.notes.core

/** The paths of new notes and folders. */
object Paths {
    /**
     * The folder and the name of the note in a typed path or in a link: "Drafts" and "What- now"
     * for "Drafts/What: now.md". "." and ".." go out, so a path never leaves the notes folder.
     * Null when no name is left. Follows split_path in desktop/src/folders.rs.
     */
    fun split(typed: String): Pair<String, String>? {
        val parts = typed.split('/').map { Md.safeName(it) }.filter { it.isNotEmpty() && it != "." && it != ".." }
        val name = Md.stripExt(parts.lastOrNull() ?: return null).trim()
        return if (name.isEmpty()) null else parts.dropLast(1).joinToString("/") to name
    }

    /** [name] with "_" for the characters that the storage of a phone does not take. */
    fun onPhone(name: String): String = name.map { if (it in "\"*:<>?|\\\u007f" || it < ' ') '_' else it }.joinToString("")

    /**
     * The names of notes, in lower case, that a link or a typed name can mean: the words as they
     * are, then the name that Quire gives to a new note, then the name of that note on a phone. So
     * "Idea.md" opens the note "Idea", "What: now" opens "What- now" and "Why?" opens "Why_". A "/"
     * at the start stays. Follows spellings in desktop/src/md.rs.
     */
    fun spellings(typed: String): List<String> {
        val raw = typed.trim().lowercase()
        // Most names need no other spelling.
        if (raw.none { it == '/' || it == '\\' } && onPhone(raw) == raw && !Md.isNote(raw)) return listOf(raw)
        val (dir, name) = split(raw) ?: return listOf(raw)
        val own = if (raw.startsWith('/')) "/" + Md.join(dir, name) else Md.join(dir, name)
        return listOf(raw, own, onPhone(own)).distinct()
    }

    /**
     * The note that a typed name, a typed path or a link opens, or null. [names] come from
     * [Md.buildNames]. A "/" at the start means the notes folder itself, so a note with that name in
     * another folder does not count.
     */
    fun note(names: Map<String, String>, typed: String): String? = spellings(typed).firstNotNullOfOrNull {
        val full = it.removePrefix("/")
        names[full]?.takeIf { p -> full == it || Md.stripExt(p).lowercase() == full }
    }

    /** A clean note name from typed text, which can end in ".md". Follows note_name in desktop/src/folders.rs. */
    fun noteName(typed: String): String {
        val name = Md.safeName(typed)
        return Md.stripExt(name).trimEnd().ifEmpty { name }
    }

    /**
     * Why the new path [path] is no good, or null: Quire hides a name in it, or the disk does not
     * take the name. [what] is "notes" or "folders". Follows refuse_name in desktop/src/folders.rs.
     */
    fun refusal(path: String, what: String): String? {
        val bad = path.split('/').find { it.startsWith(".") || it == "node_modules" || bytes(it) > MAX } ?: return null
        return when {
            bytes(bad) > MAX -> "This name is too long. Pick a shorter name."
            bad.startsWith(".") -> "Quire hides $what that start with a dot. Pick another name."
            else -> "Quire hides folders named $bad. Pick another name."
        }
    }

    /** The longest file name that a disk takes, in bytes. */
    const val MAX = 255

    fun bytes(s: String): Int = s.toByteArray().size

    /** The start of [s] that fits in [max] bytes. It never cuts a character in two. */
    fun cut(s: String, max: Int): String {
        var end = 0
        var n = 0
        while (end < s.length) {
            val c = s.codePointAt(end)
            n += if (c < 0x80) 1 else if (c < 0x800) 2 else if (c < 0x10000) 3 else 4
            if (n > max) break
            end += Character.charCount(c)
        }
        return s.substring(0, end)
    }

    /** True when [path] is in [paths]. A phone folder does not tell "ideas" from "Ideas". */
    fun taken(path: String, paths: Collection<String>): Boolean = paths.any { it.equals(path, ignoreCase = true) }

    /** The folder [dir] with the letter case of the [folders] that are there. */
    fun spelled(dir: String, folders: Collection<String>): String {
        if (dir.isEmpty() || dir in folders) return dir
        folders.find { it.equals(dir, ignoreCase = true) }?.let { return it }
        return Md.join(spelled(Md.dir(dir), folders), dir.substringAfterLast('/'))
    }
}
