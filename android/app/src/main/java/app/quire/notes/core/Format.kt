package app.quire.notes.core

/** A toolbar action. */
enum class Fmt { BOLD, ITALIC, STRIKE, CODE, LINK, WIKI, HEADING, BULLET, NUMBER, TASK, QUOTE }

/** Put [insert] in place of text[start until end], then select [selStart] to [selEnd] in the new text. */
data class FmtEdit(val start: Int, val end: Int, val insert: String, val selStart: Int, val selEnd: Int) {
    fun applyTo(text: String): String = text.substring(0, start) + insert + text.substring(end)
}

/**
 * The actions of the Markdown toolbar, as plain text edits. Each action looks at the text and
 * the selection, and gives back one replacement and the selection after it. A port of
 * desktop/src/format.rs, so both apps follow the same rules.
 */
object Format {
    /**
     * Dictated [words] for the caret at [at]: a space goes before them when the caret follows
     * a word or a punctuation mark.
     */
    fun spoken(text: String, at: Int, words: String): String {
        val w = words.trim()
        if (w.isEmpty()) return ""
        val before = text.getOrNull(at - 1)
        return if (before == null || before.isWhitespace()) w else " $w"
    }

    fun apply(text: String, a: Int, b: Int, f: Fmt): FmtEdit {
        val s = minOf(a, b).coerceIn(0, text.length)
        val e = maxOf(a, b).coerceIn(0, text.length)
        return when (f) {
            Fmt.BOLD -> marks(text, s, e, "**", Tok.BOLD)
            Fmt.ITALIC -> marks(text, s, e, "*", Tok.ITALIC)
            Fmt.STRIKE -> marks(text, s, e, "~~", Tok.STRIKE)
            Fmt.CODE -> codeBlock(text, s, e) ?: marks(text, s, e, "`", Tok.CODE)
            Fmt.LINK -> link(text, s, e)
            Fmt.WIKI -> wiki(text, s, e)
            Fmt.HEADING, Fmt.BULLET, Fmt.NUMBER, Fmt.TASK, Fmt.QUOTE -> lines(text, s, e, f)
        }
    }

    /** The text from [start] until [end]. */
    private data class Part(val start: Int, val end: Int) {
        val size get() = end - start
    }

    /** [text] in place of the text from [start] until [end]. */
    private class Change(val start: Int, val end: Int, val text: String) {
        /** How much longer the whole text gets. */
        val more get() = text.length - (end - start)
    }

    /**
     * A line that the selection touches, and what comes before its text: quote marks, spaces, and a
     * list marker with its task box or the marks of a heading.
     */
    private class Row(val at: Int, val ln: String, val line: Line) {
        /** The end of the quote marks. */
        val quote: Int

        /** The marker of a list or a heading, with the spaces after it. */
        val mark: Part
        val kind: Fmt?

        /** The level of a heading. */
        val level: Int
        val end get() = at + ln.length

        init {
            var q = 0
            while (true) q += Md.quotePrefix(ln.substring(q)) ?: break
            quote = q
            val t = ln.substring(q)
            // A year at the start of a line in a paragraph is no list number, and `- - -` is a rule.
            val plain = line == Line.TEXT || Md.isHr(t)
            val head = if (plain) null else Md.headingLine(t)
            val item = if (plain || head != null) null else Md.listLine(t)
            val start = ln.length - t.trimStart().length
            mark = Part(start, if (head != null) q + head.second.first else if (item != null) q + item.text else start)
            level = head?.first ?: 0
            kind = when {
                head != null -> Fmt.HEADING
                item == null -> null
                item.task >= 0 -> Fmt.TASK
                item.number != null -> Fmt.NUMBER
                else -> Fmt.BULLET
            }
        }

        /**
         * The places of words in the text: the cells of a table row, or the line after its marker. A
         * line that marks would break has none.
         */
        fun words(): List<Part> = when (line) {
            Line.BLANK, Line.FENCE, Line.RULE, Line.IMAGE, Line.TABLE_DELIM -> emptyList()
            Line.TABLE_HEAD, Line.TABLE_ROW -> Md.tableCells(ln).map { Part(at + it.first, at + it.last + 1) }
            else -> listOf(Part(at + mark.end, end))
        }
    }

    private fun rows(text: String, s: Int, e: Int): List<Row> {
        val lines = text.split('\n')
        val kinds = Md.lineKinds(lines)
        val out = ArrayList<Row>()
        var at = 0
        for ((i, ln) in lines.withIndex()) {
            if (at > e) break
            if (at + ln.length >= s) out.add(Row(at, ln, kinds[i]))
            at += ln.length + 1
        }
        return out
    }

    /** The inline tokens in a part of the text, with their places in the whole text. */
    private fun tokens(text: String, p: Part) = InlineMarks.tokens(text.substring(p.start, p.end)).map { it.moved(p.start) }

    private fun trimmed(text: String, a: Int, b: Int): Part = InlineMarks.trimmed(text, a, b).let { Part(it.first, it.second) }

    /**
     * The token of this kind that [p] is, or that has just [p] inside its marks. Other marks can
     * stand between them, as in `***word***`.
     */
    private fun marked(tokens: List<Token>, p: Part, kind: Tok): Token? {
        fun find(from: (Token) -> Part, to: (Token) -> Part): Token? {
            var at = p
            while (true) {
                val t = tokens.find { from(it) == at && to(it) != at } ?: return null
                if (t.kind == kind) return t
                at = to(t)
            }
        }
        val all = { t: Token -> Part(t.start, t.end) }
        val inner = { t: Token -> Part(t.from, t.to) }
        return find(all, inner) ?: find(inner, all)
    }

    /**
     * True when the marks [m] stand on both sides of [p]. One `*` is italic, two are bold and three
     * are both.
     */
    private fun between(text: String, p: Part, m: String): Boolean {
        var n = 0
        while (p.start - n > 0 && p.end + n < text.length && text[p.start - n - 1] == m[0] && text[p.end + n] == m[0]) n++
        return if (m == "*") n % 2 == 1 else n >= m.length
    }

    /**
     * Puts [m] on both sides of the selection, or takes it away when it is already there. Marks do
     * not go around spaces, list markers and line breaks, so each line gets its own.
     */
    private fun marks(text: String, s: Int, e: Int, m: String, kind: Tok): FmtEdit {
        val rows = rows(text, s, e)
        val code = rows.all { it.line == Line.CODE }
        // Each part, and the marks that it has.
        val parts = ArrayList<Pair<Part, List<Part>?>>()
        for (r in rows.filter { code || it.line != Line.CODE }.flatMap { it.words() }) {
            val a = maxOf(r.start, s)
            val b = minOf(r.end, e)
            val p = if (a < b) trimmed(text, a, b) else continue
            // Marks alone are no words.
            if (text.substring(p.start, p.end).all { it in "*_~`" }) continue
            // Marks that Markdown does not read as a pair go too.
            val own = marked(tokens(text, r), p, kind)?.let { listOf(Part(it.start, it.from), Part(it.to, it.end)) }
                ?: if (between(text, p, m)) listOf(Part(p.start - m.length, p.start), Part(p.end, p.end + m.length)) else null
            parts.add(p to own)
        }
        if (parts.isEmpty()) return if (s < e) FmtEdit(s, s, "", s, e) else caret(text, rows[0], s, m, kind)
        val off = parts.all { it.second != null }
        val changes = ArrayList<Change>()
        for ((p, own) in parts) {
            if (own == null) {
                val (open, close) = around(text.substring(p.start, p.end), m)
                changes.add(Change(p.start, p.start, open))
                changes.add(Change(p.end, p.end, close))
            } else if (off) {
                own.forEach { changes.add(Change(it.start, it.end, "")) }
            }
        }
        // The new place of `x`, with or without what goes in there.
        fun place(x: Int, with: Boolean) = x + changes.filter { it.end <= x && (with || it.start < x) }.sumOf { it.more }
        val (first, firstMarks) = parts.first()
        val (last, lastMarks) = parts.last()
        // The same words stay selected.
        if (parts.size == 1) return joined(text, changes, place(first.start, true), place(first.end, false))
        return joined(text, changes, minOf(first.start, firstMarks?.get(0)?.start ?: first.start), place(maxOf(last.end, lastMarks?.get(1)?.end ?: 0), true))
    }

    /** Marks for the words to come. The second press takes them away, or ends the marked words. */
    private fun caret(text: String, row: Row, at0: Int, m: String, kind: Tok): FmtEdit {
        val n = m.length
        // The marker of a list stays at the start of its line.
        val at = if (row.kind != null) maxOf(at0, row.at + row.mark.end) else at0
        if (between(text, Part(at, at), m)) return FmtEdit(at - n, at + n, "", at - n, at - n)
        return stepOut(row, at, kind) ?: FmtEdit(at, at, m + m, at + n, at + n)
    }

    /**
     * The caret past the marks when it is at the end of marked words, as in `**word|**`. Spaces
     * before the marks go after them, because `**word **` is not bold.
     */
    private fun stepOut(row: Row, at: Int, kind: Tok): FmtEdit? {
        val before = row.ln.substring(0, at - row.at)
        val after = row.ln.substring(at - row.at)
        val words = before.trimEnd()
        val rest = after.trimStart('*', '_', '~', '`')
        val marks = after.dropLast(rest.length)
        val insert = marks + before.substring(words.length)
        val end = words.length
        val past = end + marks.length
        val t = InlineMarks.tokens(words + insert + rest).find { it.kind == kind && it.from < end && it.to in end until past } ?: return null
        val to = if (t.end == past) at + marks.length else row.at + t.end
        return FmtEdit(row.at + end, at + marks.length, insert, to, to)
    }

    /** The changes, from first to last, as one edit. */
    private fun joined(text: String, changes: List<Change>, selStart: Int, selEnd: Int): FmtEdit {
        val start = changes.firstOrNull()?.start ?: selStart
        var end = start
        val insert = StringBuilder()
        for (c in changes) {
            insert.append(text, end, c.start).append(c.text)
            end = c.end
        }
        return FmtEdit(start, end, insert.toString(), selStart, selEnd)
    }

    /** The longest run of backticks in a text. */
    private fun ticks(t: String): Int = t.split(Regex("[^`]")).maxOf { it.length }

    /** The marks for both sides of a text. Code with backticks in it needs more of them. */
    private fun around(t: String, m: String): Pair<String, String> {
        if (m != "`" || '`' !in t) return m to m
        val run = "`".repeat(ticks(t) + 1)
        val pad = if (t.startsWith('`') || t.endsWith('`')) " " else ""
        return run + pad to pad + run
    }

    /**
     * A code block around the selected lines, or the lines of the selected code block without it.
     * Null when the selection is a part of one line, which gets the marks of inline code.
     */
    private fun codeBlock(text: String, s0: Int, e0: Int): FmtEdit? {
        val sel = text.substring(s0, e0)
        if (sel.all { it == '\n' }) return null
        var s = s0 + sel.length - sel.trimStart('\n').length
        var e = e0 - sel.length + sel.trimEnd('\n').length
        // The spaces around the selection on its first and last line belong to the code.
        val ls = text.lastIndexOf('\n', s - 1).let { if (s == 0) 0 else it + 1 }
        val le = text.indexOf('\n', e).let { if (it < 0) text.length else it }
        if (text.substring(ls, s).isBlank()) s = ls
        if (text.substring(e, le).isBlank()) e = le
        if (s == ls && e == le) openBlock(text, s, e)?.let { return it }
        if ('\n' !in sel) return null
        // Each fence needs a line of its own, and more marks than the code has.
        val body = text.substring(s, e)
        val fence = "`".repeat(maxOf(3, ticks(body) + 1))
        val before = if (s == ls) "" else "\n"
        val after = if (e == le) "" else "\n"
        val at = s + before.length + fence.length + 1
        return FmtEdit(s, e, "$before$fence\n$body\n$fence$after", at, at + body.length)
    }

    /**
     * A code block without its fences, when the whole lines from [s] to [e] are its code. The fences
     * can be in the selection too.
     */
    private fun openBlock(text: String, s: Int, e: Int): FmtEdit? {
        val lines = text.split('\n')
        val kinds = Md.lineKinds(lines)
        var a = text.substring(0, s).count { it == '\n' }
        var b = text.substring(0, e).count { it == '\n' }
        if (kinds[a] != Line.FENCE) {
            a--
            b++
        }
        if (a < 0 || b >= lines.size || a + 1 >= b || kinds[a] != Line.FENCE || kinds[b] != Line.FENCE) return null
        if (kinds.subList(a + 1, b).any { it != Line.CODE }) return null
        val start = lineStart(text, a)
        val insert = lines.subList(a + 1, b).joinToString("\n")
        return FmtEdit(start, lineStart(text, b) + lines[b].length, insert, start, start + insert.length)
    }

    /** Where line [line] of a text starts. */
    private fun lineStart(text: String, line: Int): Int {
        var at = 0
        repeat(line) { at = text.indexOf('\n', at) + 1 }
        return at
    }

    /** The selection without the spaces at its ends. */
    private fun trimSelection(text: String, s: Int, e: Int): Part = trimmed(text, s, e).let { if (it.size == 0) Part(s, s) else it }

    /**
     * A link with the selected words as its text, or with a selected web address as its address. For
     * a selection in a link, the text of that link alone.
     */
    private fun link(text: String, s0: Int, e0: Int): FmtEdit {
        val p = trimSelection(text, s0, e0)
        val (s, e) = p
        val sel = text.substring(s, e)
        val para = Md.paraRange(text, s)
        val last = lineStart(text, para.last)
        val end = text.indexOf('\n', last).let { if (it < 0) text.length else it }
        // The words, the whole link, or a part of its address.
        val here = if (s == e) null else tokens(text, Part(lineStart(text, para.first), end)).find {
            it.kind == Tok.LINK && ((it.from == s && it.to == e) || (it.start == s && it.end == e) || (it.to < s && e < it.end))
        }
        if (here != null) {
            val shown = text.substring(here.from, here.to)
            val own = shown.replace("\\[", "[").replace("\\]", "]")
            val insert = if (Md.linkText(own) == shown) own else shown
            return FmtEdit(here.start, here.end, insert, here.start, here.start + insert.length)
        }
        if (s == e && text.startsWith("[](", s - 1)) {
            InlineMarks.linkDest(text, s + 2)?.let { (address, after) ->
                val url = if (address == "url") "" else address
                return FmtEdit(s - 1, after, url, s - 1, s - 1 + url.length)
            }
        }
        if (Md.isAddress(sel)) return FmtEdit(s, e, "[](${Md.address(sel)})", s + 1, s + 1)
        val shown = Md.linkText(sel)
        val url = s + 1 + shown.length + 2
        return if (s == e) FmtEdit(s, e, "[](url)", s + 1, s + 1) else FmtEdit(s, e, "[$shown](url)", url, url + 3)
    }

    private fun wiki(text: String, s0: Int, e0: Int): FmtEdit {
        val (s, e) = trimSelection(text, s0, e0)
        val sel = text.substring(s, e)
        if (text.startsWith("[[", s - 2) && text.startsWith("]]", e)) return FmtEdit(s - 2, e + 2, sel, s - 2, e - 2)
        if (sel.length >= 4 && sel.startsWith("[[") && sel.endsWith("]]")) return FmtEdit(s, e, sel.substring(2, sel.length - 2), s, e - 4)
        return FmtEdit(s, e, "[[$sel]]", s + 2, e + 2)
    }

    /**
     * Heading, lists, tasks and quotes work on whole lines: every line that the selection touches. The
     * mark nearest to the text of a line changes, and an item keeps its indent.
     */
    private fun lines(text: String, s: Int, e: Int, f: Fmt): FmtEdit {
        // A selection that ends at the start of a line leaves that line alone.
        val touched = rows(text, s, if (e > s && text[e - 1] == '\n') e - 1 else e)
        val le = touched.last().end
        val many = touched.size > 1
        val rows = touched.filter { !many || it.ln.isNotBlank() }
        val off = rows.all { if (f == Fmt.QUOTE) it.quote > 0 else it.kind == f }
        // The last number at each open level.
        val counts = ArrayList<IntArray>()
        val changes = rows.map { r ->
            // A quote without another mark becomes the list or the heading.
            val mark = if (r.kind == null && r.quote > 0) Part(0, r.mark.end) else r.mark
            fun put(start: Int, end: Int, new: String) = Change(r.at + start, r.at + end, new)
            when {
                f == Fmt.QUOTE && off -> {
                    val q = r.ln.indexOf('>')
                    val space = r.ln.getOrNull(q + 1)
                    put(q, if (space == ' ' || space == '\t') q + 2 else q + 1, "")
                }
                f == Fmt.QUOTE -> put(0, 0, "> ")
                f == Fmt.HEADING -> {
                    // A heading has no indent. After three marks comes none.
                    val next = if (r.kind == f) (r.level + 1) % 4 else 1
                    put(if (mark.start == 0) 0 else r.quote, mark.end, if (next == 0) "" else "#".repeat(next) + " ")
                }
                off -> put(mark.start, mark.end, "")
                f == Fmt.NUMBER -> {
                    val level = Md.level(r.ln.substring(r.quote))
                    while (counts.isNotEmpty() && counts.last()[0] > level) counts.removeAt(counts.size - 1)
                    if (counts.isEmpty() || counts.last()[0] < level) counts.add(intArrayOf(level, 0))
                    put(mark.start, mark.end, "${++counts.last()[1]}. ")
                }
                f == Fmt.TASK -> put(mark.start, mark.end, "- [ ] ")
                else -> put(mark.start, mark.end, "- ")
            }
        }
        if (many) return joined(text, changes, touched[0].at, le + changes.sumOf { it.more })
        // One line: the caret keeps its place in the text of the line.
        val c = changes[0]
        fun at(x: Int) = if (x >= c.end) minOf(x, le) + c.more else if (x < c.start) x else c.start + c.text.length
        return joined(text, changes, at(s), at(e))
    }
}
