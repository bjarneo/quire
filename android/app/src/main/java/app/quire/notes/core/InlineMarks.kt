package app.quire.notes.core

enum class Tok {
    CODE, WIKI, BOLD, ITALIC, STRIKE, LINK, IMAGE, TAG,

    /** A backslash and a mark, which shows as the mark. */
    ESCAPE,
}

/**
 * One piece of inline Markdown. It goes from [start] until [end] with its marks, and the preview
 * shows [from] until [to]. [url] is the address of a link, the note of a note link, the file of an
 * image or the name of a tag.
 */
data class Token(val kind: Tok, val start: Int, val end: Int, val from: Int, val to: Int, val url: String = "") {
    /** The same token [n] characters further in the text. */
    fun moved(n: Int) = copy(start = start + n, end = end + n, from = from + n, to = to + n)
}

/**
 * Inline Markdown: the marks inside a line, or inside the lines of a paragraph. The rules are
 * CommonMark's, with the design's `[[note links]]` and `#tags` and GitHub's `~~strike~~`. A port
 * of desktop/src/inline.rs. The code points decide, not regular expressions, because `\w` in a
 * pattern does not mean the same letters on the phone and in the tests.
 */
object InlineMarks {
    /**
     * More open marks than this do not go into each other, and a longer run is no mark. Each view
     * draws one token inside another, so a line of nothing but marks must not nest without an end.
     */
    private const val MAX_OPEN = 32
    private const val MAX_RUN = 9

    /**
     * A run of `*`, `_` or `~~` that can open or close a token. The marks go from the side of the
     * text, so [at] and [len] are what is left, and [run] is the length at first.
     */
    private class Run(val mark: Char, var at: Int, var len: Int, val open: Boolean, val close: Boolean) {
        val run = len
    }

    /** A `[` or `![` that waits for its `](address)`, and how many runs come before it. */
    private class Bracket(val at: Int, val image: Boolean, val runs: Int)

    /** The inline tokens of a text, in order. The tokens inside a token come right after it. */
    fun tokens(s: String): List<Token> {
        val out = ArrayList<Token>()
        val runs = ArrayList<Run>()
        val brackets = ArrayList<Bracket>()
        // A link holds no other link, so the first `dead` brackets, which hold one, make none.
        var dead = 0
        var ticks: Map<Int, Int>? = null
        // The next `]` or line break after the last `[[`, so a line of brackets is read once.
        var endOfWiki = 0
        var i = 0
        while (i < s.length) {
            val at = i++
            val c = s[at]
            when {
                c == '\\' && isMark(s, i) -> {
                    i++
                    out.add(Token(Tok.ESCAPE, at, i, at + 1, i))
                }
                c == '`' -> {
                    i = scan(s, i) { it == '`' }
                    val last = ticks ?: tickRuns(s).also { ticks = it }
                    if ((last[i - at] ?: -1) >= i) {
                        val t = code(s, at, i)
                        out.add(t)
                        i = t.end
                    }
                }
                c == '[' || (c == '!' && s.getOrNull(i) == '[') -> {
                    val image = c == '!'
                    val open = if (image) i else at
                    i = open + 1
                    // In `[[[note]]]` the outer brackets are text.
                    if (s.getOrNull(i) == '[' && s.getOrNull(i + 1) != '[') {
                        if (endOfWiki <= i) endOfWiki = scan(s, i + 1) { it != ']' && it != '\n' }
                        val t = wiki(s, open, endOfWiki)
                        if (t != null) {
                            i = t.end
                            if (image && Md.isImage(t.url)) {
                                out.add(embed(s, t))
                            } else {
                                dead = brackets.size
                                out.add(t)
                            }
                            continue
                        }
                    }
                    brackets.add(Bracket(at, image, runs.size))
                }
                c == ']' -> {
                    val o = brackets.removeLastOrNull() ?: continue
                    val live = o.image || brackets.size >= dead
                    dead = minOf(dead, brackets.size)
                    if (!live || s.getOrNull(i) != '(') continue
                    val (url, end) = linkDest(s, i + 1) ?: continue
                    val from = if (o.image) o.at + 2 else o.at + 1
                    // A link without a text has nothing to press.
                    if (url.isEmpty() || (!o.image && scan(s, from) { it.isWhitespace() } >= at)) continue
                    val own = runs.subList(o.runs, runs.size)
                    emphasis(own, out)
                    own.clear()
                    if (!o.image) dead = brackets.size
                    out.add(Token(if (o.image) Tok.IMAGE else Tok.LINK, o.at, end, from, at, url))
                    i = end
                }
                c == '*' || c == '_' || c == '~' -> {
                    i = scan(s, i) { it == c }
                    val len = i - at
                    if (len > MAX_RUN || (c == '~' && len != 2)) continue
                    val before = if (at == 0) null else s.codePointBefore(at)
                    val after = if (i == s.length) null else s.codePointAt(i)
                    val (open, close) = flanks(c, before, after)
                    runs.add(Run(c, at, len, open, close))
                }
                c == '#' -> {
                    val end = tagEnd(s, at)
                    if (end > 0) {
                        out.add(Token(Tok.TAG, at, end, at, end, s.substring(at + 1, end)))
                        i = end
                    }
                }
                c == 'h' || c == 'H' -> i = maxOf(i, addressEnd(s, at))
            }
        }
        emphasis(runs, out)
        out.sortWith(compareBy<Token> { it.start }.thenByDescending { it.end })
        // A tag in the text of a link is part of the link.
        var link = 0
        return out.filter { t ->
            val inLink = t.start < link
            if (!inLink && (t.kind == Tok.LINK || t.kind == Tok.IMAGE)) link = t.end
            !inLink || t.kind != Tok.TAG
        }
    }

    /** The index after the last token that is inside the token at [i]. */
    fun inside(tokens: List<Token>, i: Int): Int {
        var k = i + 1
        while (k < tokens.size && tokens[k].start < tokens[i].end) k++
        return k
    }

    /** The text without its marks, as the preview shows it. */
    fun plain(s: String): String {
        val hide = ArrayList<IntArray>()
        for (t in tokens(s)) {
            hide.add(intArrayOf(t.start, t.from))
            hide.add(intArrayOf(t.to, t.end))
        }
        hide.sortWith(compareBy({ it[0] }, { it[1] }))
        val out = StringBuilder(s.length)
        var at = 0
        for ((a, b) in hide) {
            if (a > at) out.append(s, at, a)
            at = maxOf(at, b)
        }
        return out.append(s, at, s.length).toString()
    }

    /** The first index at or after [from] where [ok] does not hold. */
    private inline fun scan(s: String, from: Int, ok: (Char) -> Boolean): Int {
        var j = from
        while (j < s.length && ok(s[j])) j++
        return j
    }

    /** [from] until [to] without the spaces around it. */
    fun trimmed(s: String, from: Int, to: Int): Pair<Int, Int> {
        var a = from
        var b = to
        while (a < b && s[a].isWhitespace()) a++
        while (b > a && s[b - 1].isWhitespace()) b--
        return a to b
    }

    /** True when an ASCII mark is at [i], which a backslash before it makes text. */
    private fun isMark(s: String, i: Int): Boolean = i < s.length && (s[i] in '!'..'/' || s[i] in ':'..'@' || s[i] in '['..'`' || s[i] in '{'..'~')

    /** A letter or a number of any language, or an accent that follows one: `å` can be `a` and a ring. */
    fun isLetter(c: Int): Boolean = Character.isAlphabetic(c) || c in 0x300..0x36f || when (Character.getType(c).toByte()) {
        Character.DECIMAL_DIGIT_NUMBER, Character.LETTER_NUMBER, Character.OTHER_NUMBER -> true
        else -> false
    }

    /**
     * Whether a run of marks between two characters can open a token, and whether it can close one.
     * Marks beside a space do not, so `2 * 3 * 4` stays. Marks inside a word do, but for `_`, so
     * `snake_case` stays. CommonMark looks at every punctuation mark here. This looks only at the
     * ones that start or end a phrase, because `**Pris:**100` is bold to its writer.
     */
    private fun flanks(mark: Char, before: Int?, after: Int?): Pair<Boolean, Boolean> {
        fun space(c: Int?) = c == null || Character.isWhitespace(c) || Character.isSpaceChar(c)
        fun word(c: Int?) = c != null && isLetter(c)
        val ends = after != null && ")]}>»”’.,:;!?…\"'".indexOf(after.toChar()) >= 0 && after < 0x10000
        val starts = before != null && "([{<«“‘„\"'".indexOf(before.toChar()) >= 0 && before < 0x10000
        val open = !space(after) && !(ends && word(before))
        val close = !space(before) && !(starts && word(after))
        return if (mark == '_') (open && !word(before)) to (close && !word(after)) else open to close
    }

    /**
     * CommonMark's `process emphasis`: each run that can close looks back for the nearest run that
     * opened with the same mark.
     */
    private fun emphasis(runs: List<Run>, out: MutableList<Token>) {
        val open = ArrayList<Run>()
        // The runs before this place did not open for this sort of closing run, so none looks twice.
        val floor = IntArray(18)
        for (r in runs) {
            while (r.close && r.len > 0) {
                val sort = "*_~".indexOf(r.mark) * 6 + (if (r.open) 3 else 0) + r.run % 3
                var k = open.size - 1
                while (k >= floor[sort] && !pairs(open[k], r)) k--
                if (k < floor[sort]) {
                    floor[sort] = open.size
                    break
                }
                while (open.size > k + 1) open.removeAt(open.size - 1)
                for (f in floor.indices) floor[f] = minOf(floor[f], k)
                val o = open[k]
                val n = if (o.len > 1 && r.len > 1) 2 else 1
                val kind = if (r.mark == '~') Tok.STRIKE else if (n == 2) Tok.BOLD else Tok.ITALIC
                o.len -= n
                out.add(Token(kind, o.at + o.len, r.at + n, o.at + o.len + n, r.at))
                r.at += n
                r.len -= n
                if (o.len == 0) open.removeAt(k)
            }
            if (r.open && r.len > 0) {
                if (open.size == MAX_OPEN) {
                    open.removeAt(0)
                    for (f in floor.indices) floor[f] = maxOf(0, floor[f] - 1)
                }
                open.add(r)
            }
        }
    }

    /**
     * The rule of three keeps `*a**b*` as one token: runs that open and close at the same time do
     * not pair when their lengths add up to a multiple of three.
     */
    private fun pairs(o: Run, c: Run): Boolean =
        o.mark == c.mark && (c.mark == '~' || !(o.close || c.open) || (o.run + c.run) % 3 != 0 || (o.run % 3 == 0 && c.run % 3 == 0))

    /** Where the last run of backticks of each length starts. */
    private fun tickRuns(s: String): Map<Int, Int> {
        val last = HashMap<Int, Int>()
        var i = scan(s, 0) { it != '`' }
        while (i < s.length) {
            val end = scan(s, i) { it == '`' }
            last[end - i] = i
            i = scan(s, end) { it != '`' }
        }
        return last
    }

    /**
     * The code between the run of backticks from [at] until [i] and the next run of that length,
     * which is there. One space at each side goes, so that code can start with a backtick.
     */
    private fun code(s: String, at: Int, i: Int): Token {
        var a = i
        var end = i
        while (end - a != i - at) {
            a = scan(s, end) { it != '`' }
            end = scan(s, a) { it == '`' }
        }
        fun space(k: Int) = s[k] == ' ' || s[k] == '\n'
        val pad = if (space(i) && space(a - 1) && (i until a).any { !space(it) }) 1 else 0
        return Token(Tok.CODE, at, end, i + pad, a - pad)
    }

    /** The `[[note]]` or `[[note|other text]]` with its `[[` at [at] and the next `]` at [close]. */
    private fun wiki(s: String, at: Int, close: Int): Token? {
        if (!s.startsWith("]]", close)) return null
        val text = s.substring(at + 2, close)
        val url = Md.linkTarget(text)
        if (url.isEmpty()) return null
        val pipe = text.indexOf('|')
        val name = if (pipe < 0) text.length else if (text.substring(0, pipe).endsWith('\\')) pipe - 1 else pipe
        val other = if (pipe < 0) 0 to 0 else trimmed(s, at + 2 + pipe + 1, close)
        val (from, to) = if (other.first < other.second) other else trimmed(s, at + 2, at + 2 + name)
        return Token(Tok.WIKI, at, close + 2, from, to, url)
    }

    /** `![[Photos/cat.png]]` in a sentence shows as `cat`, as `![cat](Photos/cat.png)` does. */
    private fun embed(s: String, t: Token): Token {
        val pipe = s.indexOf('|', t.start + 2)
        val (from, to) = trimmed(s, t.start + 2, if (pipe in 0 until t.end) pipe else t.end - 2)
        val name = s.substring(from, to)
        val stem = name.lastIndexOf('/') + 1
        return Token(Tok.IMAGE, t.start - 1, t.end, from + stem, from + maxOf(stem, name.lastIndexOf('.')), t.url)
    }

    /**
     * The address from [i], which follows `](`, and the place after its `)`. Brackets in an address
     * come in pairs, as in `Rust_(programming_language)`. A `"title"` can follow, and it is left out.
     */
    fun linkDest(s: String, i: Int): Pair<String, Int>? {
        fun space(k: Int) = scan(s, k) { it.isWhitespace() }
        fun next(k: Int) = if (s[k] == '\\' && isMark(s, k + 1)) k + 2 else k + 1
        val start = space(i)
        val url: String
        var k: Int
        if (s.getOrNull(start) == '<') {
            k = start + 1
            while (k < s.length && s[k] != '<' && s[k] != '>' && s[k] != '\n') k = next(k)
            if (s.getOrNull(k) != '>') return null
            url = s.substring(start + 1, k)
            k++
        } else {
            var depth = 0
            k = start
            while (k < s.length) {
                val c = s[k]
                if ((c == ')' && depth == 0) || c.isWhitespace() || c.isISOControl()) break
                if (c == '(') depth++ else if (c == ')') depth--
                // More open brackets than this make no address. CommonMark allows a limit.
                if (depth > 32) return null
                k = next(k)
            }
            if (depth != 0) return null
            url = s.substring(start, k)
        }
        val end = k
        k = space(k)
        val q = s.getOrNull(k)
        if (k > end && (q == '"' || q == '\'' || q == '(')) {
            val close = if (q == '(') ')' else q
            k++
            while (s.getOrNull(k) != close) {
                if (k >= s.length || (close == ')' && s[k] == '(')) return null
                k = next(k)
            }
            k = space(k + 1)
        }
        return if (s.getOrNull(k) == ')') unescape(url) to k + 1 else null
    }

    /** A text without the backslashes before its marks. */
    private fun unescape(s: String): String {
        val out = StringBuilder(s.length)
        var i = 0
        while (i < s.length) {
            if (s[i] == '\\' && isMark(s, i + 1)) i++
            out.append(s[i++])
        }
        return out.toString()
    }

    /**
     * The end of a `#tag` at [i], or -1: a letter, then letters, numbers, `_`, `/` and `-`. A `_`
     * before the tag and at its end is a mark, as in `_#tag_`.
     */
    private fun tagEnd(s: String, i: Int): Int {
        var b = i
        while (b > 0 && s[b - 1] == '_') b--
        val before = if (b == 0) ' '.code else s.codePointBefore(b)
        if (isLetter(before) || before == '#'.code || before == '&'.code || before == '/'.code) return -1
        if (i + 1 >= s.length || !Character.isAlphabetic(s.codePointAt(i + 1))) return -1
        var k = i + 1
        while (k < s.length) {
            val c = s.codePointAt(k)
            if (!isLetter(c) && c != '_'.code && c != '/'.code && c != '-'.code) break
            k += Character.charCount(c)
        }
        while (s[k - 1] == '_') k--
        return k
    }

    /** The end of a web address at [i] in the text, or -1. It holds no marks, so `__main__` stays in it. */
    private fun addressEnd(s: String, i: Int): Int {
        if (!s.startsWith("http://", i, ignoreCase = true) && !s.startsWith("https://", i, ignoreCase = true)) return -1
        if (i > 0 && isLetter(s.codePointBefore(i))) return -1
        var k = scan(s, i) { !it.isWhitespace() && it !in "<>[]`\"" }
        // The marks around an address are not part of it, as in `**https://quire.app**`.
        while (s[k - 1] in "?!.,:;*_~'()") k--
        return k
    }
}
