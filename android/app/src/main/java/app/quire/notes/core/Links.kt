package app.quire.notes.core

/** The links to a note that gets another name or another folder. */
object Links {
    /**
     * [text] after the note [old] became [new]. Each link that opened the note still opens it, and
     * a link to another note stays as it is, also when that note has the same name. [before] and
     * [after] are the names from [Md.buildNames] before and after the change.
     *
     * A link by name gets the new name, and a link with the folder in it gets the new path. A link
     * by name also gets the path when its name opens another note now. After a move, a link by name
     * that still works stays as it is.
     */
    fun follow(text: String, old: String, new: String, before: Map<String, String>, after: Map<String, String>): String {
        if ("[[" !in text) return text
        val name = Md.base(new)
        val path = Md.stripExt(new)
        val sameName = Md.base(old) == name
        return Md.wikiRe.replace(text) { m ->
            val (target, alias) = Md.splitLink(m.groupValues[1])
            val byPath = '/' in target
            when {
                Paths.note(before, target) != old -> m.value
                sameName && !byPath && Paths.note(after, target) == new -> m.value
                byPath || Md.resolve(after, name) != new -> "[[$path$alias]]"
                else -> "[[$name$alias]]"
            }
        }
    }
}
