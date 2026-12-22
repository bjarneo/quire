package app.quire.notes.core

import java.text.Collator

data class Heading(val level: Int, val text: String, val line: Int)
/** A match at [i] on line [li], and at [pos] in the note. [len] can differ from the length of the query. */
data class Hit(val li: Int, val i: Int, val pos: Int, val ln: String, val len: Int)
data class SearchResult(val path: String, val hits: List<Hit>, val nameHit: Boolean)
data class TagCount(val tag: String, val n: Int)
data class Backlink(val path: String, val n: Int)
data class Fuzzy(val score: Double, val idx: List<Int>)

/** A block of the rendered preview. [line] is the first source line of the block. */
sealed class Block {
    abstract val line: Int
}

data class BCode(override val line: Int, val code: String) : Block()
data class BHead(override val line: Int, val level: Int, val text: String, val index: Int) : Block()
data class BHr(override val line: Int) : Block()
data class BQuote(override val line: Int, val text: String) : Block()
data class BPara(override val line: Int, val text: String) : Block()
data class LItem(val level: Int, val mk: String, val task: Boolean, val done: Boolean, val text: String, val line: Int)
data class BList(override val line: Int, val ordered: Boolean, val items: List<LItem>) : Block()

/** A line of nothing but images. */
data class BImage(override val line: Int, val images: List<Img>) : Block()

/** The alignment of a table column, from the colons in its delimiter cell. */
enum class TAlign { LEFT, CENTER, RIGHT }

/**
 * What a line of a note is. Code, tables and the text of a list item depend on the lines above, so
 * the editor, the preview and the document facts all ask [Md.lineKinds].
 */
enum class Line {
    BLANK,

    /** The marks that start or end a code block. */
    FENCE,
    CODE,
    HEADING,
    RULE,
    IMAGE,
    QUOTE,

    /** The first line of a list item. */
    ITEM,

    /** A line under a list item that belongs to its text, indented or not. */
    MORE,
    TABLE_HEAD,
    TABLE_DELIM,
    TABLE_ROW,

    /** A line of a paragraph. */
    TEXT,
}

/** A list line: the spaces before the marker, the marker, the task box and where the text starts. */
class ListLine(
    val indent: Int,
    /** The end of the marker, which starts at [indent]. */
    val markerEnd: Int,
    /** The end of the spaces after the marker. */
    val after: Int,
    /** The start of the task box, or -1. The box ends at [text], with one space. */
    val task: Int,
    val done: Boolean,
    val text: Int,
    /** The number of an ordered marker, or null. */
    val number: Long?,
)

/** A table: the alignment of each column, the header cells and the body rows. Each row has one cell for each column. */
data class BTable(override val line: Int, val align: List<TAlign>, val head: List<String>, val rows: List<List<String>>) : Block()

/**
 * An image in a note: `![alt](src)`, or `![[name]]` as other Markdown apps write an embed.
 * With [embed], [src] is a file name to find anywhere in the notes folder.
 */
data class Img(val alt: String, val src: String, val embed: Boolean)

/** Pure Markdown helpers. Each one follows the prototype in design/Quire.dc.html. */
object Md {
    /** The order of names in a list, in the language of the phone. */
    val collator: Collator = Collator.getInstance()

    private val mdExt = Regex("""\.md$""", RegexOption.IGNORE_CASE)
    private val badName = Regex("""[\\/:]""")

    fun base(p: String): String = p.substring(p.lastIndexOf('/') + 1).replace(mdExt, "")
    fun dir(p: String): String {
        val i = p.lastIndexOf('/')
        return if (i < 0) "" else p.substring(0, i)
    }

    fun join(d: String, n: String): String = if (d.isNotEmpty()) "$d/$n" else n
    fun stripExt(p: String): String = p.replace(mdExt, "")
    fun safeName(s: String): String = s.replace(badName, "-").trim()
    fun isNote(name: String): Boolean = name.endsWith(".md", ignoreCase = true)

    /** True when [path] is inside the folder [dir] or one of its subfolders. */
    fun inDir(path: String, dir: String): Boolean = dir.isNotEmpty() && path.startsWith("$dir/")

    /**
     * The name in .trash for a deleted folder: its path with " - " for "/", for example
     * "Drafts - Old" for Drafts/Old. When [taken] says the name is in use, " 2", " 3" and so on follow.
     */
    fun trashDirName(dir: String, taken: (String) -> Boolean): String {
        val base = dir.split('/').joinToString(" - ")
        var name = base
        var n = 2
        while (taken(name)) name = "$base ${n++}"
        return name
    }

    /** Maps lowercase note names and lowercase paths without .md to a path. */
    fun buildNames(paths: Collection<String>): Map<String, String> {
        val m = HashMap<String, String>()
        for (p in paths.sorted()) {
            val b = base(p).lowercase()
            if (b !in m) m[b] = p
            m[stripExt(p).lowercase()] = p
        }
        return m
    }

    fun resolve(names: Map<String, String>, name: String?): String? = names[(name ?: "").trim().lowercase()]

    fun folderList(folders: Collection<String>, paths: Collection<String>): List<String> {
        val set = HashSet(folders)
        for (p in paths) {
            val d = dir(p)
            if (d.isNotEmpty()) set.add(d)
        }
        return set.sortedWith { a, b -> collator.compare(a, b) }
    }

    // Lines. A port of the line rules in desktop/src/md.rs.

    /**
     * A heading line, `## Title ##`: its level and the range of its text, without the marks and
     * the spaces around it. Up to three spaces can come before the marks.
     */
    fun headingLine(ln: String): Pair<Int, IntRange>? {
        val ind = ln.length - ln.trimStart(' ').length
        var i = ind
        while (i < ln.length && ln[i] == '#') i++
        val level = i - ind
        var start = i
        while (start < ln.length && ln[start].isWhitespace()) start++
        if (ind > 3 || level !in 1..6 || start == i) return null
        val text = ln.substring(start).trimEnd()
        // Marks at the end close the heading when a space comes before them, so `# C#` keeps its mark.
        val open = text.trimEnd('#')
        val len = if (open.isEmpty() || open.last().isWhitespace()) open.trimEnd().length else text.length
        return level to (start until start + len)
    }

    /** A line of three or more `-`, `*` or `_`, with any spaces between them. */
    fun isHr(l: String): Boolean {
        val m = l.trimStart().firstOrNull() ?: return false
        return (m == '-' || m == '*' || m == '_') && l.all { it == m || it.isWhitespace() } && l.count { it == m } >= 3
    }

    /** The end of the quote prefix of a line, or null when the line is no quote. */
    fun quotePrefix(l: String): Int? {
        var i = l.length - l.trimStart().length
        if (l.getOrNull(i) != '>') return null
        while (i < l.length && l[i] == '>') i++
        return if (i < l.length && l[i].isWhitespace()) i + 1 else i
    }

    fun listLine(ln: String): ListLine? {
        val indent = ln.length - ln.trimStart().length
        var i = indent
        var number: Long? = null
        val c = ln.getOrNull(i) ?: return null
        if (c == '-' || c == '*' || c == '+') {
            i++
        } else {
            while (i < ln.length && ln[i] in '0'..'9') i++
            // CommonMark takes up to nine digits, so a phone number is text.
            if (i - indent !in 1..9 || i == ln.length || (ln[i] != '.' && ln[i] != ')')) return null
            number = ln.substring(indent, i).toLong()
            i++
        }
        val markerEnd = i
        while (i < ln.length && ln[i].isWhitespace()) i++
        if (i == markerEnd) return null
        val box = i + 3 < ln.length && ln[i] == '[' && ln[i + 1] in " xX" && ln[i + 2] == ']' && ln[i + 3].isWhitespace()
        return ListLine(indent, markerEnd, i, if (box) i else -1, box && ln[i + 1] != ' ', if (box) i + 4 else i, number)
    }

    /** The level of a line in a list. The design moves an item in for each two spaces, or for a tab. */
    fun level(ln: String): Int {
        var n = 0
        for (c in ln) n += if (c == '\t') 2 else if (c.isWhitespace()) 1 else break
        return n / 2
    }

    /** The fence that started a code block: its mark, how many of them, and the columns before them. */
    private class Fence(val mark: Char, val len: Int, val indent: Int) {
        /** True when a line ends the code block: the same mark, at least as many, and no text. */
        fun closes(ln: String): Boolean {
            val t = ln.trim()
            return t.length >= len && t.all { it == mark }
        }
    }

    /**
     * The fence that a line starts, three or more of one mark. With a backtick later on the line it
     * is inline code, as in "```npm i``` installs".
     */
    private fun fenceOpen(ln: String): Fence? {
        val t = ln.trimStart()
        val mark = t.firstOrNull() ?: return null
        if (mark != '`' && mark != '~') return null
        var len = 0
        while (len < t.length && t[len] == mark) len++
        if (len < 3 || (mark == '`' && t.indexOf('`', len) >= 0)) return null
        return Fence(mark, len, columns(ln, ln.length - t.length))
    }

    /** The width of the first [end] characters of a line, with a tab stop each four columns. */
    private fun columns(ln: String, end: Int): Int {
        var n = 0
        for (i in 0 until end) n = if (ln[i] == '\t') n + 4 - n % 4 else n + 1
        return n
    }

    /** A line of code without the spaces that its fence has before it too. */
    private fun unindent(ln: String, cols: Int): String {
        var i = 0
        while (i < ln.length && (ln[i] == ' ' || ln[i] == '\t') && columns(ln, i) < cols) i++
        return ln.substring(i)
    }

    /** The fence that follows the marker of a list item, as in "- ```js". */
    private fun itemFence(ln: String, l: ListLine): Fence? = fenceOpen(ln.substring(l.text))?.let { Fence(it.mark, it.len, columns(ln, l.text)) }

    /** The kind of each line, and the fence of a code block that has no end. */
    private fun scanLines(lines: List<String>): Pair<List<Line>, Fence?> {
        val out = ArrayList<Line>(lines.size)
        var fence: Fence? = null
        // The level of the first line of the paragraph above.
        var para = 0
        while (out.size < lines.size) {
            val ln = lines[out.size]
            val last = out.lastOrNull()
            val f = fence
            if (f != null) {
                val end = f.closes(ln)
                out.add(if (end) Line.FENCE else Line.CODE)
                if (end) fence = null
                continue
            }
            val open = fenceOpen(ln)
            // Under the lines of a paragraph only 1 starts a list, as in CommonMark, so a line that
            // starts with "2026." or "17. mai" stays text.
            val item = listLine(ln)?.takeIf { last != Line.TEXT || level(ln) < para || it.number == null || it.number == 1L }
            out.add(
                when {
                    ln.isBlank() -> Line.BLANK
                    open != null -> {
                        fence = open
                        Line.FENCE
                    }
                    headingLine(ln) != null -> Line.HEADING
                    isHr(ln) -> Line.RULE
                    imageLine(ln) != null -> Line.IMAGE
                    quotePrefix(ln) != null -> Line.QUOTE
                    item != null -> {
                        // The code block of an item can start right after its marker.
                        fence = itemFence(ln, item)
                        Line.ITEM
                    }
                    tableAt(lines, out.size) != null -> {
                        out.add(Line.TABLE_HEAD)
                        out.add(Line.TABLE_DELIM)
                        while (tableRowAt(lines, out.size)) out.add(Line.TABLE_ROW)
                        continue
                    }
                    last == Line.ITEM || last == Line.MORE -> Line.MORE
                    else -> {
                        if (last != Line.TEXT) para = level(ln)
                        Line.TEXT
                    }
                }
            )
        }
        return out to fence
    }

    /** The kind of each line of a note. */
    fun lineKinds(lines: List<String>): List<Line> = scanLines(lines).first

    /** True when [at] is inside a code block of [text]. On a fence, the side that the code is on counts. */
    fun inCode(text: String, at: Int): Boolean = scanLines(text.substring(0, at.coerceIn(0, text.length)).split('\n')).second != null

    // Headings for the outline.

    fun headings(text: String): List<Heading> {
        val lines = text.split('\n')
        val out = ArrayList<Heading>()
        lineKinds(lines).forEachIndexed { i, kind ->
            if (kind != Line.HEADING) return@forEachIndexed
            val (level, r) = headingLine(lines[i]) ?: return@forEachIndexed
            if (!r.isEmpty()) out.add(Heading(level, InlineMarks.plain(lines[i].substring(r.first, r.last + 1)), i))
        }
        return out
    }

    /** The lines of a note that are in no code block. */
    private fun textLines(t: String): List<String> {
        val lines = t.split('\n')
        val kinds = lineKinds(lines)
        return lines.filterIndexed { i, _ -> kinds[i] != Line.FENCE && kinds[i] != Line.CODE }
    }

    /** Every `#tag` in a note, lowercased and once each. The preview draws the same ones as tags. */
    fun noteTags(text: String): Set<String> {
        val seen = LinkedHashSet<String>()
        if ('#' !in text) return seen
        for (ln in textLines(text)) {
            if ('#' in ln) InlineMarks.tokens(ln).forEach { if (it.kind == Tok.TAG) seen.add(it.url.lowercase()) }
        }
        return seen
    }

    fun tags(files: Map<String, String>): List<TagCount> {
        val m = HashMap<String, Int>()
        for (txt in files.values) {
            if (Lock.isLocked(txt)) continue
            for (tag in noteTags(txt)) m[tag] = (m[tag] ?: 0) + 1
        }
        return m.keys
            .sortedWith(compareByDescending<String> { m[it] }.thenComparator { a, b -> collator.compare(a, b) })
            .map { TagCount(it, m.getValue(it)) }
    }

    // Full-text search.

    /**
     * The places in a line that match [ql], a query in lowercase. A few letters change their
     * length in lowercase, such as "İ", so a match in the lowercase copy goes back to the letters
     * it is from.
     */
    private fun findAll(ln: String, ql: String): List<IntRange> {
        val low = ln.lowercase()
        val hits = ArrayList<IntRange>()
        var i = low.indexOf(ql)
        while (i >= 0) {
            hits.add(i until i + ql.length)
            i = low.indexOf(ql, i + ql.length)
        }
        if (hits.isEmpty() || ln.all { it.code < 128 }) return hits
        // Where the letter at each place in the lowercase copy starts and ends in the line.
        val from = IntArray(low.length)
        val to = IntArray(low.length)
        var at = 0
        var k = 0
        while (k < ln.length) {
            val end = k + Character.charCount(ln.codePointAt(k))
            repeat(ln.substring(k, end).lowercase().length) {
                if (at < low.length) {
                    from[at] = k
                    to[at++] = end
                }
            }
            k = end
        }
        return hits.map { from[it.first] until to[it.last] }
    }

    fun search(files: Map<String, String>, q: String): List<SearchResult> {
        val ql = q.lowercase()
        if (ql.isEmpty()) return emptyList()
        val out = ArrayList<SearchResult>()
        for ((p, txt) in files) {
            // The text of a locked note is sealed, so search has nothing to find in it.
            if (Lock.isLocked(txt)) continue
            val hits = ArrayList<Hit>()
            var off = 0
            txt.split('\n').forEachIndexed { li, ln ->
                for (r in findAll(ln, ql)) hits.add(Hit(li, r.first, off + r.first, ln, r.last + 1 - r.first))
                off += ln.length + 1
            }
            val nameHit = base(p).lowercase().contains(ql)
            if (hits.isNotEmpty() || nameHit) out.add(SearchResult(p, hits, nameHit))
        }
        return out.sortedWith(
            compareByDescending<SearchResult> { it.nameHit }
                .thenByDescending { it.hits.size }
                .thenComparator { a, b -> collator.compare(a.path, b.path) }
        )
    }

    /**
     * The words around the match from [a] until [b] of a line: about 28 characters before it and 90
     * after it. A cut falls between two words, and "…" stands for the text that is left out.
     */
    fun excerpt(ln: String, a: Int, b: Int): Triple<String, String, String> {
        val s = a.coerceIn(0, ln.length)
        val e = b.coerceIn(s, ln.length)
        var from = maxOf(0, s - 28)
        if (from > 0) {
            val gap = (from until s).firstOrNull { ln[it].isWhitespace() }
            // Never between the two halves of an emoji.
            from = gap ?: if (ln[from].isLowSurrogate()) from + 1 else from
        }
        var to = minOf(ln.length, e + 90)
        if (to < ln.length) {
            val gap = (e until to).lastOrNull { ln[it].isWhitespace() }
            to = gap ?: if (ln[to].isLowSurrogate()) to - 1 else to
        }
        return Triple(
            (if (from > 0) "…" else "") + ln.substring(from, s).trimStart(),
            ln.substring(s, e),
            if (to < ln.length) ln.substring(e, to).trimEnd() + "…" else ln.substring(e),
        )
    }

    // Backlinks.
    val wikiRe = Regex("""\[\[([^\]\n]+)\]\]""")

    fun backlinks(files: Map<String, String>, active: String): List<Backlink> {
        val b = base(active).lowercase()
        val full = stripExt(active).lowercase()
        val out = ArrayList<Backlink>()
        for (p in files.keys.sortedWith { x, y -> collator.compare(x, y) }) {
            if (p == active) continue
            val n = wikiRe.findAll(files.getValue(p)).count {
                Paths.spellings(linkTarget(it.groupValues[1])).any { t -> t == b || t.removePrefix("/") == full }
            }
            if (n > 0) out.add(Backlink(p, n))
        }
        return out
    }

    // Word count.
    private val wordRe = Regex("""[\p{L}\p{N}][\p{L}\p{N}'’-]*""")

    fun words(t: String): Int = textLines(t).sumOf { wordRe.findAll(it).count() }

    /** The first and last line of the paragraph that holds [pos]. */
    fun paraRange(text: String, pos: Int): IntRange {
        val lines = text.split('\n')
        var li = 0
        var acc = 0
        while (li < lines.size - 1) {
            if (pos <= acc + lines[li].length) break
            acc += lines[li].length + 1
            li++
        }
        if (lines[li].isBlank()) return li..li
        var a = li
        var b = li
        while (a > 0 && lines[a - 1].isNotBlank()) a--
        while (b < lines.size - 1 && lines[b + 1].isNotBlank()) b++
        return a..b
    }

    // Fuzzy match for the quick switcher and the command palette.
    private fun isSep(ch: Char) = ch.isWhitespace() || ch == '/' || ch == '_' || ch == '-'

    fun fuzzy(q: String, s: String): Fuzzy? {
        val ql = q.lowercase()
        val sl = s.lowercase()
        val sub = sl.indexOf(ql)
        if (sub >= 0) {
            val score = 1000 - sub * 2 - s.length * 0.1 + (if (sub == 0) 50 else 0)
            return Fuzzy(score, (sub until sub + ql.length).toList())
        }
        var j = 0
        var prev = -2
        var score = 0.0
        val idx = ArrayList<Int>()
        var i = 0
        while (i < sl.length && j < ql.length) {
            if (sl[i] == ql[j]) {
                idx.add(i)
                score += (if (i == prev + 1) 4 else 1) + (if (i == 0 || isSep(sl[i - 1])) 3 else 0)
                prev = i
                j++
            }
            i++
        }
        return if (j < ql.length) null else Fuzzy(score, idx)
    }

    /**
     * Applies list continuation for an Enter press at [pos] in [v].
     * Returns the new text and caret, or null when Enter inserts a plain line break.
     */
    fun continueList(v: String, pos: Int): Pair<String, Int>? {
        val ls = if (pos <= 0) 0 else v.lastIndexOf('\n', pos - 1) + 1
        val lines = v.split('\n')
        val i = v.substring(0, pos).count { it == '\n' }
        val line = lines[i]
        // A rule such as "- - -", a line of code and a year in a paragraph are no list items.
        val l = listLine(line) ?: return null
        if (lineKinds(lines)[i] != Line.ITEM) return null
        val text = line.substring(l.text).trimStart()
        if (pos - ls < line.length - text.length) return null
        if (text.isEmpty()) return (v.substring(0, ls) + v.substring(ls + line.length)) to ls
        val mk = if (l.number != null) "${l.number + 1}${line[l.markerEnd - 1]}" else line.substring(l.indent, l.markerEnd)
        val ins = "\n" + line.substring(0, l.indent) + mk + line.substring(l.markerEnd, l.after) + (if (l.task >= 0) "[ ] " else "")
        return (v.substring(0, pos) + ins + v.substring(pos)) to (pos + ins.length)
    }

    /** A new number for the list marker at [start] until [end] in the text. */
    data class NumEdit(val start: Int, val end: Int, val num: String)

    /** What a line is to a numbered list: an item, a line inside the list, or the end of it. */
    private enum class Part { ITEM, INSIDE, STOP }

    /**
     * Numbers the ordered list that holds line [at] again, one step apart from its first item.
     * Only the items at the level of line [at] change. The preview counts the same way. A port of
     * renumber in desktop/src/md.rs.
     */
    fun renumber(text: String, at: Int): List<NumEdit> {
        val lines = text.split('\n')
        if (at !in lines.indices) return emptyList()
        val kinds = lineKinds(lines)
        // The mark after the number of an item, or null for another line.
        fun delim(i: Int): Char? {
            if (kinds[i] != Line.ITEM) return null
            val l = listLine(lines[i])
            return if (l?.number == null) null else lines[i][l.markerEnd - 1]
        }
        val mark = delim(at) ?: return emptyList()
        val my = level(lines[at])
        fun part(i: Int): Part {
            // Code is inside when its fence is, and a fence at the level of the list ends it.
            if (kinds[i] == Line.BLANK || kinds[i] == Line.MORE || kinds[i] == Line.CODE) return Part.INSIDE
            val lv = level(lines[i])
            return if (lv > my) Part.INSIDE else if (lv == my && delim(i) == mark) Part.ITEM else Part.STOP
        }
        var first = at
        for (i in at - 1 downTo 0) {
            val p = part(i)
            if (p == Part.STOP) break
            if (p == Part.ITEM) first = i
        }
        val out = ArrayList<NumEdit>()
        var start = 0
        for (i in 0 until first) start += lines[i].length + 1
        var next: Long? = null
        for (i in first until lines.size) {
            val p = part(i)
            if (p == Part.STOP) break
            val l = if (p == Part.ITEM) listLine(lines[i]) else null
            if (l?.number != null) {
                val n = next ?: l.number
                next = n + 1
                if (l.number != n) out.add(NumEdit(start + l.indent, start + l.markerEnd - 1, n.toString()))
            }
            start += lines[i].length + 1
        }
        return out
    }

    /** Numbers the ordered list at [caret] again. The caret keeps its place in the text. */
    fun renumberAt(text: String, caret: Int): Pair<String, Int> {
        val line = text.substring(0, caret.coerceIn(0, text.length)).count { it == '\n' }
        val edits = renumber(text, line)
        if (edits.isEmpty()) return text to caret
        val sb = StringBuilder(text)
        var c = caret
        for (e in edits.asReversed()) {
            sb.replace(e.start, e.end, e.num)
            if (e.start < caret) c += e.num.length - (e.end - e.start)
        }
        return sb.toString() to c
    }

    /** Rewrites [[old]] and [[old|alias]] to the new note name. */
    fun rewriteLinks(text: String, oldBase: String, newBase: String): String {
        val re = Regex("""\[\[""" + Regex.escape(oldBase) + """(\|[^\]]*)?\]\]""", RegexOption.IGNORE_CASE)
        return re.replace(text) { "[[" + newBase + (it.groups[1]?.value ?: "") + "]]" }
    }

    private val taskBox = Regex("""\[([ xX])\]""")

    fun toggleTaskLine(line: String): String {
        val m = taskBox.find(line) ?: return line
        return line.replaceRange(m.range, if (m.groupValues[1] == " ") "[x]" else "[ ]")
    }

    /** The target of a `[[link|alias]]`, and the rest with its `|`. In a table a `\` comes before the `|`. */
    fun splitLink(inner: String): Pair<String, String> {
        val target = inner.substringBefore('|').let { if (it.length < inner.length) it.removeSuffix("\\") else it }
        return target to inner.substring(target.length)
    }

    /** The target of a `[[link|alias]]`, without the alias. */
    fun linkTarget(inner: String): String = splitLink(inner).first.trim().replace('\u00a0', ' ')

    /**
     * Finds the wiki link that holds [at] in a note. Returns the link range and the target. Code
     * holds no links, and an embed of an image file is no link, so following it never makes a note.
     */
    fun linkAt(text: String, at: Int): Pair<IntRange, String>? {
        val ls = if (at <= 0) 0 else text.lastIndexOf('\n', at - 1) + 1
        val le = text.indexOf('\n', at).let { if (it < 0) text.length else it }
        val t = InlineMarks.tokens(text.substring(ls, le)).find { it.kind == Tok.WIKI && at - ls in it.start..it.end } ?: return null
        return if (isImage(t.url) || inCode(text, ls)) null else (ls + t.start until ls + t.end) to t.url
    }

    /** True when a line starts another block, so it ends a table. */
    private fun isStart(l: String) =
        fenceOpen(l) != null || headingLine(l) != null || quotePrefix(l) != null || listLine(l) != null || isHr(l) || imageLine(l) != null

    // Tables (GitHub Flavored Markdown). A port of the table functions in desktop/src/md.rs.

    /** True when the character at [i] comes after an odd number of backslashes. */
    private fun escaped(s: String, i: Int): Boolean {
        var n = 0
        var k = i - 1
        while (k >= 0 && s[k] == '\\') {
            n++
            k--
        }
        return n % 2 == 1
    }

    /** The offsets of the pipes that split a table row. A backslash before a pipe makes it text. */
    fun tablePipes(ln: String): List<Int> = ln.indices.filter { ln[it] == '|' && !escaped(ln, it) }

    /**
     * The cells of a table row, as ranges without the spaces around them. A pipe at the start or at
     * the end of the line is a border, not a cell.
     */
    fun tableCells(ln: String): List<IntRange> {
        var start = ln.length - ln.trimStart().length
        var end = ln.trimEnd().length
        if (start < end && ln[start] == '|') start++
        if (end > start && ln[end - 1] == '|' && !escaped(ln, end - 1)) end--
        fun trim(a: Int, z: Int): IntRange {
            var x = a
            var y = z
            while (x < y && ln[x].isWhitespace()) x++
            while (y > x && ln[y - 1].isWhitespace()) y--
            return x until y
        }
        val out = ArrayList<IntRange>()
        var a = start
        for (i in start until end) {
            if (ln[i] == '|' && !escaped(ln, i)) {
                out.add(trim(a, i))
                a = i + 1
            }
        }
        out.add(trim(a, end))
        return out
    }

    /** The column alignments of a delimiter row such as `| :--- | :---: | ---: |`, or null when the line is no delimiter row. */
    fun tableDelim(ln: String): List<TAlign>? {
        if (!ln.contains('|')) return null
        return tableCells(ln).map { r ->
            val c = ln.substring(r.first, r.last + 1)
            val left = c.startsWith(":")
            val rest = if (left) c.substring(1) else c
            val right = rest.endsWith(":")
            val dashes = if (right) rest.dropLast(1) else rest
            if (dashes.isEmpty() || dashes.any { it != '-' }) return null
            when {
                left && right -> TAlign.CENTER
                right -> TAlign.RIGHT
                else -> TAlign.LEFT
            }
        }
    }

    /** The column alignments when a table starts at line [i]: a row with a pipe, then a delimiter row with the same number of cells. */
    private fun tableAt(lines: List<String>, i: Int): List<TAlign>? {
        val head = lines[i]
        if (isStart(head) || tablePipes(head).isEmpty()) return null
        val align = tableDelim(lines.getOrNull(i + 1) ?: return null) ?: return null
        return if (tableCells(head).size == align.size) align else null
    }

    /** True when line [i] is a table row: not blank, and no start of another block. */
    private fun tableRowAt(lines: List<String>, i: Int) = i < lines.size && lines[i].isNotBlank() && !isStart(lines[i])

    /** The text of each cell in a row, with a backslash and a pipe as a pipe, as many cells as the table has columns. */
    private fun rowCells(ln: String, n: Int): List<String> {
        val cells = tableCells(ln).take(n).map { ln.substring(it.first, it.last + 1).replace("\\|", "|") }
        return cells + List(n - cells.size) { "" }
    }

    /** The file types that the preview shows as images, and that sync carries next to the notes. */
    val IMAGE_EXT = listOf("png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif")

    /** True when [path] names an image file, by its extension. */
    fun isImage(path: String): Boolean {
        val i = path.lastIndexOf('.')
        if (i < 0) return false
        val e = path.substring(i + 1)
        return IMAGE_EXT.any { it.equals(e, ignoreCase = true) }
    }

    /** The images of a line that holds only images, with spaces between them. */
    fun imageLine(l: String): List<Img>? {
        var rest = l.trim()
        if (!rest.startsWith("![")) return null
        val out = ArrayList<Img>()
        while (rest.isNotEmpty()) {
            val (img, used) = imageAt(rest) ?: return null
            out.add(img)
            rest = rest.substring(used).trimStart()
        }
        return out
    }

    /** One image at the start of [s], and how many characters it takes. */
    fun imageAt(s: String): Pair<Img, Int>? {
        if (s.startsWith("![[")) {
            val inner = s.substring(3)
            val end = inner.indexOf("]]")
            if (end < 0) return null
            val name = inner.substring(0, end).split('|')[0].trim()
            if (name.isEmpty() || !isImage(name)) return null
            val file = name.substringAfterLast('/')
            val alt = if (file.contains('.')) file.substringBeforeLast('.') else file
            return Img(alt, name, true) to 3 + end + 2
        }
        if (!s.startsWith("![")) return null
        val inner = s.substring(2)
        val close = inner.indexOf("](")
        if (close < 0) return null
        val alt = inner.substring(0, close)
        if (alt.any { it == '[' || it == ']' || it == '\n' }) return null
        val from = 2 + close + 2
        // A path with spaces is no Markdown address, but the picture shows all the same.
        val (dest, end) = InlineMarks.linkDest(s, from)
            ?: s.indexOf(')', from).takeIf { it >= 0 }?.let { s.substring(from, it).trim() to it + 1 }
            ?: return null
        if (dest.isEmpty()) return null
        // A path can have %20 and other escapes. A web address keeps them.
        return Img(alt, if (dest.contains("://")) dest else percentDecode(dest), false) to end
    }

    fun percentDecode(s: String): String {
        val b = s.toByteArray(Charsets.UTF_8)
        val out = java.io.ByteArrayOutputStream(b.size)
        fun hex(c: Byte): Int? = Character.digit(c.toInt().toChar(), 16).takeIf { it >= 0 && c.toInt() in 0..127 }
        var i = 0
        while (i < b.size) {
            if (b[i] == '%'.code.toByte() && i + 2 < b.size) {
                val h = hex(b[i + 1])
                val l = hex(b[i + 2])
                if (h != null && l != null) {
                    out.write(h * 16 + l)
                    i += 3
                    continue
                }
            }
            out.write(b[i].toInt())
            i++
        }
        val bytes = out.toByteArray()
        // Bytes that are not UTF-8 give the text back as it was.
        val dec = Charsets.UTF_8.newDecoder()
        return try {
            dec.decode(java.nio.ByteBuffer.wrap(bytes)).toString()
        } catch (e: java.nio.charset.CharacterCodingException) {
            s
        }
    }

    /** A path for a Markdown link: spaces and the characters that end a link become escapes. */
    fun linkPath(p: String): String {
        val out = StringBuilder(p.length)
        for (c in p) {
            when (c) {
                ' ' -> out.append("%20")
                '(' -> out.append("%28")
                ')' -> out.append("%29")
                '<' -> out.append("%3C")
                '>' -> out.append("%3E")
                else -> out.append(c)
            }
        }
        return out.toString()
    }

    /** True for one web address and nothing else. */
    fun isAddress(s: String): Boolean = (s.startsWith("https://") || s.startsWith("http://")) && s.length > 8 && s.none { it.isWhitespace() }

    /** A web address for the `(…)` of a link. One that a link would cut short goes in `<…>`. */
    fun address(url: String): String {
        if (InlineMarks.linkDest("$url)", 0) == (url to url.length + 1)) return url
        return "<" + url.replace("\\", "%5C").replace("<", "%3C").replace(">", "%3E") + ">"
    }

    /**
     * A text for the `[…]` of a link. Brackets and a last backslash that would break the link get a
     * backslash.
     */
    fun linkText(t: String): String {
        val link = "[$t](u)"
        val whole = InlineMarks.tokens(link).firstOrNull()?.let { it.kind == Tok.LINK && it.start == 0 && it.end == link.length } == true
        return if (whole) t else t.replace("[", "\\[").replace("]", "\\]") + (if (escaped(t, t.length)) "\\" else "")
    }

    /** [to] written relative to the folder [fromDir], both relative to the notes folder, with ../ to go up. */
    fun relative(fromDir: String, to: String): String {
        val a = fromDir.split('/').filter { it.isNotEmpty() }
        val b = to.split('/').filter { it.isNotEmpty() }
        var same = 0
        while (same < a.size && same < b.size && a[same] == b[same]) same++
        return (List(a.size - same) { ".." } + b.drop(same)).joinToString("/")
    }

    /** [rel] inside the folder [dir], with . and .. resolved. Null when it leaves the notes folder. */
    fun resolvePath(dir: String, rel: String): String? {
        val parts = if (rel.startsWith("/")) ArrayList() else ArrayList(dir.split('/').filter { it.isNotEmpty() })
        for (seg in rel.split('/')) {
            when (seg) {
                "", "." -> {}
                ".." -> {
                    if (parts.isEmpty()) return null
                    parts.removeAt(parts.size - 1)
                }
                else -> parts.add(seg)
            }
        }
        return parts.joinToString("/")
    }

    /** [name] with a number before the extension, "name 2.png", until [taken] says no file has it. */
    fun uniqueName(name: String, taken: (String) -> Boolean): String {
        val i = name.lastIndexOf('.')
        val stem = if (i >= 0) name.substring(0, i) else name
        val ext = if (i >= 0) name.substring(i + 1) else ""
        var n = 1
        while (true) {
            val cand = when {
                n == 1 -> name
                ext.isEmpty() -> "$stem $n"
                else -> "$stem $n.$ext"
            }
            if (!taken(cand)) return cand
            n++
        }
    }

    /**
     * The name in .trash for a deleted file: its path with " - " for "/", for example
     * "Drafts - Plan.md". When [taken] says the name is in use, a number goes before the extension.
     */
    fun trashFileName(path: String, taken: (String) -> Boolean): String {
        val name = path.replace("/", " - ")
        val i = name.lastIndexOf('.')
        val stem = if (i >= 0) name.substring(0, i) else name
        val ext = if (i >= 0) name.substring(i + 1) else "md"
        var cand = name
        var n = 2
        while (taken(cand)) cand = "$stem ${n++}.$ext"
        return cand
    }

    /**
     * The lines of a paragraph, a quote or a list item, joined so that each one keeps its own
     * line, as in the source. Spaces around a line go. A backslash or two spaces that end a line
     * mark a line break in Markdown, and the line breaks anyway, so the mark goes too. A backslash
     * at the end of the last line stays, as Markdown keeps it. Follows join_lines in desktop/src/md.rs.
     */
    fun joinLines(lines: List<String>): String {
        val out = StringBuilder()
        lines.forEachIndexed { i, l ->
            var t = l.trim()
            if (i + 1 < lines.size && t.endsWith("\\") && !t.dropLast(1).endsWith("\\")) t = t.dropLast(1).trimEnd()
            if (i > 0) out.append('\n')
            out.append(t)
        }
        return out.toString()
    }

    private class OpenList(val level: Int, val mark: Char, var n: Long)

    /** Splits a note into preview blocks. A port of blocks in desktop/src/md.rs. */
    fun parseBlocks(text: String): List<Block> {
        val lines = text.split('\n')
        val kinds = lineKinds(lines)
        // The first line at or after `i` of another kind.
        fun end(i: Int, kind: Line): Int {
            var j = i
            while (j < kinds.size && kinds[j] == kind) j++
            return j
        }
        val out = ArrayList<Block>()
        var i = 0
        var hi = 0
        // The open numbered lists: the level, the mark after the number, and the last number. A
        // list counts on from its first number, the way CommonMark does, so `1. 1. 1.` shows as
        // 1, 2 and 3.
        val lists = ArrayList<OpenList>()
        while (i < lines.size) {
            val ln = lines[i]
            val start = i++
            // A blank line ends no list, and neither does a block that is indented under an item.
            if (kinds[start] != Line.BLANK && kinds[start] != Line.ITEM) lists.removeAll { it.level >= level(ln) }
            when (val kind = kinds[start]) {
                Line.BLANK -> {}
                Line.FENCE -> {
                    val to = end(i, Line.CODE)
                    out.add(codeBlock(start, lines.subList(i, to), fenceOpen(ln)))
                    // The line after the code is its closing fence, or there is none.
                    i = to + 1
                }
                Line.HEADING -> {
                    val (level, r) = headingLine(ln) ?: continue
                    out.add(BHead(start, minOf(level, 3), ln.substring(r.first, r.last + 1), hi))
                    // The outline leaves an empty heading out.
                    if (!r.isEmpty()) hi++
                }
                Line.RULE -> out.add(BHr(start))
                Line.IMAGE -> out.add(BImage(start, imageLine(ln) ?: emptyList()))
                Line.QUOTE -> {
                    i = end(start, Line.QUOTE)
                    out.add(BQuote(start, joinLines(lines.subList(start, i).map { it.substring(quotePrefix(it) ?: 0) })))
                }
                Line.ITEM -> {
                    val items = ArrayList<LItem>()
                    var fence: Fence? = null
                    i = start
                    while (fence == null && i < lines.size && kinds[i] == Line.ITEM) {
                        val raw = lines[i]
                        val l = listLine(raw) ?: break
                        val itemLine = i
                        fence = itemFence(raw, l)
                        // Lines under an item that start no new block belong to the item.
                        val to = end(i + 1, Line.MORE)
                        val own = listOf(if (fence != null) "" else raw.substring(l.text)) + lines.subList(i + 1, to)
                        i = to
                        val level = level(raw)
                        val mark = raw[l.markerEnd - 1]
                        // An item ends the deeper lists, and a list of another type at its own level.
                        lists.removeAll { it.level > level || (it.level == level && it.mark != mark) }
                        val mk = if (l.number != null) {
                            val open = lists.lastOrNull()?.takeIf { it.level == level }
                            if (open != null) open.n++ else lists.add(OpenList(level, mark, l.number))
                            "${lists.last().n}$mark"
                        } else {
                            raw.substring(l.indent, l.markerEnd)
                        }
                        // The line of the marker, so a tap on the task box finds the line.
                        items.add(LItem(level, mk, l.task >= 0, l.done, joinLines(own), itemLine))
                    }
                    out.add(BList(start, items[0].mk.any { it.isDigit() }, items))
                    // The code block that starts after the marker of the last item.
                    if (fence != null) {
                        val to = end(i, Line.CODE)
                        out.add(codeBlock(i, lines.subList(i, to), fence))
                        i = to + 1
                    }
                }
                Line.TABLE_HEAD -> {
                    val align = tableAt(lines, start) ?: emptyList()
                    i = end(start + 2, Line.TABLE_ROW)
                    out.add(BTable(start, align, rowCells(ln, align.size), lines.subList(start + 2, i).map { rowCells(it, align.size) }))
                }
                // Every other line is text.
                else -> {
                    i = end(start, kind)
                    out.add(BPara(start, joinLines(lines.subList(start, i))))
                }
            }
        }
        return out
    }

    /** A code block without the indent of its fence. */
    private fun codeBlock(line: Int, code: List<String>, fence: Fence?) = BCode(line, code.joinToString("\n") { unindent(it, fence?.indent ?: 0) })
}
