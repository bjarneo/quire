package app.quire.notes.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import app.quire.notes.core.InlineMarks
import app.quire.notes.core.Line
import app.quire.notes.core.Md
import app.quire.notes.core.Paths
import app.quire.notes.core.Tok
import app.quire.notes.core.Token

private fun Color.dim(a: Float) = if (a >= 1f) this else copy(alpha = alpha * a)

/**
 * Live syntax highlighting for source mode. Follows hl(), hlLine() and hlInline() in the prototype.
 * The text stays the same, so the editor can use an identity offset mapping.
 */
object Highlighter {
    private class Ctx(
        val b: AnnotatedString.Builder,
        val decos: MutableList<Deco>,
        val c: QColors,
        val a: Float,
        val off: Int,
        val names: Map<String, String>,
    ) {
        fun sp(s: Int, e: Int, st: SpanStyle?) {
            if (st == null || e <= s) return
            b.addStyle(if (st.color != Color.Unspecified) st.copy(color = st.color.dim(a)) else st, off + s, off + e)
        }

        private val mk = SpanStyle(color = c.mark, fontWeight = FontWeight.W400, fontStyle = FontStyle.Normal, textDecoration = TextDecoration.None)
        private val mkPlain = SpanStyle(color = c.mark)

        /**
         * A marker, such as the stars of bold text. Inside a styled line, it takes the style of the
         * line off. In plain text, the colour is enough: each font span costs time in every layout
         * of the note, so they make typing slow in a long note.
         */
        fun mk(s: Int, e: Int, base: SpanStyle?) = sp(s, e, if (base == null) mkPlain else mk)
        fun deco(s: Int, e: Int, color: Color, kind: DecoKind, dashed: Boolean = false, radius: Int = 0) {
            decos.add(Deco(off + s, off + e, color.dim(a), kind, dashed, radius.dp))
        }
    }

    private fun merge(base: SpanStyle?, st: SpanStyle) = base?.merge(st) ?: st

    /** Inline highlighting for the characters [from] until [to] of a line. */
    private fun inline(s: String, from: Int, base: SpanStyle?, x: Ctx, to: Int = s.length) {
        val t = InlineMarks.tokens(s.substring(from, to)).map { it.moved(from) }
        tokens(s, from, to, t, 0, t.size, base, false, x)
    }

    /** The characters [from] until [to] of a line, which hold the tokens [first] until [last]. [link] is true in the text of a link, which keeps its colour. */
    private fun tokens(s: String, from: Int, to: Int, all: List<Token>, first: Int, last: Int, base: SpanStyle?, link: Boolean, x: Ctx) {
        val c = x.c
        var at = from
        var i = first
        while (i < last) {
            val t = all[i]
            val next = InlineMarks.inside(all, i)
            x.sp(at, t.start, base)
            when (t.kind) {
                Tok.ESCAPE -> x.sp(t.start, t.end, base)
                Tok.CODE -> {
                    x.mk(t.start, t.from, base)
                    x.sp(t.from, t.to, merge(base, SpanStyle(color = c.ink2)))
                    x.deco(t.from, t.to, c.code, DecoKind.Box)
                    x.mk(t.to, t.end, base)
                }
                Tok.WIKI -> {
                    val a = t.start + 2
                    val b = t.end - 2
                    x.mk(t.start, a, base)
                    if (Md.isImage(t.url)) {
                        // A link to an image file is no note link: the second ink, with no underline.
                        x.sp(a, b, merge(base, SpanStyle(color = c.ink2)))
                    } else {
                        val ok = Paths.note(x.names, t.url) != null
                        x.sp(a, b, merge(base, SpanStyle(color = if (ok) c.acc else c.mute)))
                        x.deco(a, b, if (ok) c.linkLine else c.mark, DecoKind.Underline, dashed = !ok)
                    }
                    x.mk(b, t.end, base)
                }
                Tok.TAG -> {
                    x.sp(t.start, t.end, merge(base, SpanStyle(color = c.acc)))
                    x.deco(t.start, t.end, c.soft, DecoKind.Box, radius = 3)
                }
                // The `!` of an image stays plain, and an embed `![[cat.png]]` shows its whole name.
                Tok.IMAGE -> {
                    val embed = s[t.end - 1] == ']'
                    x.sp(t.start, t.start + 1, base)
                    x.mk(t.start + 1, if (embed) t.start + 3 else t.from, base)
                    if (embed) x.sp(t.start + 3, t.end - 2, merge(base, SpanStyle(color = c.ink2)))
                    else tokens(s, t.from, t.to, all, i + 1, next, merge(base, SpanStyle(color = c.acc)), true, x)
                    x.mk(if (embed) t.end - 2 else t.to, t.end, base)
                }
                Tok.BOLD, Tok.ITALIC, Tok.STRIKE, Tok.LINK -> {
                    val st = when (t.kind) {
                        Tok.BOLD -> SpanStyle(fontWeight = FontWeight.W600, color = if (link) Color.Unspecified else c.ink)
                        Tok.ITALIC -> SpanStyle(fontStyle = FontStyle.Italic)
                        Tok.STRIKE -> SpanStyle(textDecoration = TextDecoration.LineThrough, color = c.mute)
                        else -> SpanStyle(color = c.acc)
                    }
                    x.mk(t.start, t.from, base)
                    tokens(s, t.from, t.to, all, i + 1, next, merge(base, st), link || t.kind == Tok.LINK, x)
                    x.mk(t.to, t.end, base)
                }
            }
            at = t.end
            i = next
        }
        x.sp(at, to, base)
    }

    /** A table line: the pipes and the delimiter row in the marker colour, the header cells bold, and inline Markdown in each cell. */
    private fun tableLine(ln: String, part: Line, x: Ctx) {
        val c = x.c
        if (part == Line.TABLE_DELIM) {
            x.sp(0, ln.length, SpanStyle(color = c.mark))
            return
        }
        for (i in Md.tablePipes(ln)) x.mk(i, i + 1, null)
        val base = if (part == Line.TABLE_HEAD) SpanStyle(fontWeight = FontWeight.W600, color = c.ink) else null
        for (r in Md.tableCells(ln)) inline(ln, r.first, base, x, r.last + 1)
    }

    private fun line(ln: String, kind: Line, x: Ctx) {
        val c = x.c
        val head = if (kind == Line.HEADING) Md.headingLine(ln) else null
        val quote = if (kind == Line.QUOTE) Md.quotePrefix(ln) else null
        val item = if (kind == Line.ITEM) Md.listLine(ln) else null
        when {
            kind == Line.TABLE_HEAD || kind == Line.TABLE_DELIM || kind == Line.TABLE_ROW -> tableLine(ln, kind, x)
            kind == Line.RULE -> x.sp(0, ln.length, SpanStyle(color = c.mark))
            head != null -> {
                val start = head.second.first
                x.sp(0, start, SpanStyle(color = c.acc.copy(alpha = .6f)))
                inline(ln, start, SpanStyle(fontWeight = FontWeight.W600, color = c.ink), x)
            }
            quote != null -> {
                x.sp(0, quote, SpanStyle(color = c.acc))
                inline(ln, quote, SpanStyle(fontStyle = FontStyle.Italic, color = c.ink2), x)
            }
            item != null -> {
                x.sp(item.indent, item.after, SpanStyle(color = c.acc))
                if (item.task >= 0) x.sp(item.task, item.text, SpanStyle(color = if (item.done) c.mute else c.acc))
                inline(ln, item.text, if (item.done) SpanStyle(color = c.mute, textDecoration = TextDecoration.LineThrough) else null, x)
            }
            else -> inline(ln, 0, null, x)
        }
    }

    fun highlight(text: String, c: QColors, names: Map<String, String>, dim: IntRange?, hit: TextRange?): Rich {
        val b = AnnotatedString.Builder(text.length + 16)
        b.append(text)
        val decos = ArrayList<Deco>()
        var off = 0
        val lines = text.split('\n')
        // What a line is can depend on the lines around it, so the kinds come first.
        val kinds = Md.lineKinds(lines)
        fun inCode(i: Int) = kinds.getOrNull(i).let { it == Line.FENCE || it == Line.CODE }
        // Whether the code block of the line above goes on.
        var open = false
        for ((i, ln) in lines.withIndex()) {
            val a = if (dim != null && (i < dim.first || i > dim.last)) 0.28f else 1f
            val x = Ctx(b, decos, c, a, off, names)
            val kind = kinds[i]
            if (inCode(i)) {
                // The first and the last line of a code block have its round corners.
                val last = (kind == Line.FENCE && open) || !inCode(i + 1)
                decos.add(Deco(off, off + ln.length, c.code.dim(a), DecoKind.LineBg, first = !open, last = last))
                x.sp(0, ln.length, SpanStyle(color = if (kind == Line.FENCE) c.mark else c.ink2))
                open = !last
            } else {
                if (a < 1f) x.sp(0, ln.length, SpanStyle(color = c.ink))
                line(ln, kind, x)
            }
            off += ln.length + 1
        }
        if (hit != null && hit.max <= text.length && hit.max > hit.min) {
            decos.add(Deco(hit.min, hit.max, c.soft, DecoKind.Box, radius = 3.dp))
        }
        return Rich(b.toAnnotatedString(), decos)
    }
}

/** What preview links and tags do when tapped. */
interface PreviewActions {
    fun openLink(target: String)
    fun searchTag(tag: String)
    fun openUrl(url: String)
}

/**
 * Inline Markdown for preview mode. Follows inl() in the prototype.
 * Tags and inline code get a narrow no-break space on each side, so their rounded background has room.
 */
object Inline {
    private const val PAD = '\u202f'

    fun build(s: String, c: QColors, names: Map<String, String>, mono: FontFamily, act: PreviewActions): Rich {
        val b = AnnotatedString.Builder()
        val decos = ArrayList<Deco>()
        Page(s, InlineMarks.tokens(s), b, decos, c, names, mono, act).draw(0, s.length, 0, Int.MAX_VALUE, false, false)
        return Rich(b.toAnnotatedString(), decos)
    }

    private class Page(
        val s: String,
        val all: List<Token>,
        val b: AnnotatedString.Builder,
        val decos: MutableList<Deco>,
        val c: QColors,
        val names: Map<String, String>,
        val mono: FontFamily,
        val act: PreviewActions,
    ) {
        /** The characters [from] until [to], which hold the tokens [first] until [last], inside `~~strike~~` or a link or not. */
        fun draw(from: Int, to: Int, first: Int, last: Int, struck: Boolean, link: Boolean) {
            var at = from
            var i = first
            while (i < minOf(last, all.size)) {
                val t = all[i]
                val next = InlineMarks.inside(all, i)
                b.append(s, at, t.start)
                val inner = { draw(t.from, t.to, i + 1, next, struck || t.kind == Tok.STRIKE, link || t.kind == Tok.LINK) }
                when (t.kind) {
                    Tok.ESCAPE -> b.append(s, t.from, t.to)
                    Tok.BOLD -> b.withStyle(SpanStyle(fontWeight = FontWeight.W600)) { inner() }
                    Tok.ITALIC -> b.withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { inner() }
                    Tok.STRIKE -> b.withStyle(SpanStyle(color = c.mute, textDecoration = TextDecoration.LineThrough)) { inner() }
                    // An image inside a sentence shows its alt text. Lines of images are blocks.
                    Tok.IMAGE -> b.withStyle(SpanStyle(color = if (link) Color.Unspecified else c.mute, fontStyle = FontStyle.Italic)) {
                        if (t.from == t.to) append("image") else inner()
                    }
                    Tok.CODE -> chip(0.8f, 0.12f, c.code) {
                        b.withStyle(SpanStyle(fontFamily = mono, fontSize = 0.8.em)) { append(s.substring(t.from, t.to).replace('\n', ' ')) }
                    }
                    Tok.TAG -> chip(0.72f, 0.18f, c.soft) {
                        b.withLink(LinkAnnotation.Clickable("tag") { act.searchTag(t.url) }) {
                            withStyle(SpanStyle(fontFamily = mono, fontSize = 0.72.em, fontStyle = FontStyle.Normal, color = c.acc)) { append(s, t.from, t.to) }
                        }
                    }
                    Tok.WIKI -> {
                        val ok = Paths.note(names, t.url) != null
                        val st = b.length
                        b.withLink(LinkAnnotation.Clickable("wiki") { act.openLink(t.url) }) {
                            withStyle(SpanStyle(color = if (ok) c.acc else c.mute)) { append(s, t.from, t.to) }
                        }
                        decos.add(Deco(st, b.length, if (ok) c.linkLinePreview else c.mark, DecoKind.Underline, dashed = !ok))
                    }
                    Tok.LINK -> {
                        val line = if (struck) TextDecoration.combine(listOf(TextDecoration.LineThrough, TextDecoration.Underline)) else TextDecoration.Underline
                        b.withLink(LinkAnnotation.Clickable("url") { act.openUrl(t.url) }) {
                            withStyle(SpanStyle(color = c.acc, textDecoration = line)) { inner() }
                        }
                    }
                }
                at = t.end
                i = next
            }
            b.append(s, at, to)
        }

        /** A run with a rounded background, [em] times the size of the text around it. */
        private fun chip(em: Float, padV: Float, bg: Color, text: () -> Unit) {
            val st = b.length
            b.append(PAD)
            text()
            b.append(PAD)
            decos.add(Deco(st, b.length, bg, DecoKind.Box, radius = 4.dp, em = em, padV = padV))
        }
    }
}
