package app.quire.notes.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Markdown rules and the editing helpers with odd text: Norwegian letters, emoji, combining
 * marks and unfinished marks. `desktop/src/markdown_tests.rs` has the same cases.
 */
class MdRulesTest {
    /** Runs a toolbar action on [text], where `|` marks the selection, and marks the new selection. */
    private fun act(text: String, f: Fmt): String {
        val a = text.indexOf('|')
        val t2 = text.replaceFirst("|", "")
        val b = t2.indexOf('|').let { if (it < 0) a else it }
        val t = t2.replaceFirst("|", "")
        val ed = Format.apply(t, a, b, f)
        val out = StringBuilder(ed.applyTo(t)).insert(ed.selEnd, '|')
        if (ed.selStart != ed.selEnd) out.insert(ed.selStart, '|')
        return out.toString()
    }

    @Test
    fun marksGoBesideLettersOfMoreThanOneByte() {
        assertEquals("på*|* ", act("på| ", Fmt.ITALIC))
        assertEquals("blå`|bær|`", act("blå|bær|", Fmt.CODE))
        assertEquals("€**|x|**€", act("€|x|€", Fmt.BOLD))
        assertEquals("🙂~~|x|~~🙂", act("🙂|x|🙂", Fmt.STRIKE))
    }

    @Test
    fun aNameWithoutMdStaysWhole() {
        for (name in listOf("åre", "Blåba", "€x", "🙂", "å", "", "md", "a.m")) {
            assertEquals(name, Md.stripExt(name))
            assertEquals(name, Md.base("Mappe/$name"))
        }
        assertEquals("Blåbær", Md.stripExt("Blåbær.MD"))
        assertEquals("Øre", Md.base("Ærfugl/Øre.md"))
    }

    @Test
    fun searchFindsTheLettersOfTheNote() {
        fun find(text: String, q: String): List<String> = Md.search(mapOf("a.md" to text), q).flatMap { it.hits }.map { h ->
            assertEquals(h.ln.substring(h.i, h.i + h.len), text.substring(h.pos, h.pos + h.len))
            text.substring(h.pos, h.pos + h.len)
        }
        assertEquals(listOf("Blåbær", "BLÅBÆR"), find("Blåbær\nog BLÅBÆR", "blåbær"))
        assertEquals(listOf("x"), find("İİİİ x", "x"))
        assertEquals(listOf("høst"), find("İstanbul på høsten", "HØST"))
        assertEquals("a line with a longer and a shorter lowercase letter", listOf("æ", "æ"), find("aæ İ ẞ æ", "æ"))
        assertEquals(listOf("STRAẞE"), find("STRAẞE", "straße"))
        assertEquals(listOf("aa", "aa"), find("aaaa", "aa"))
    }

    /** The blocks of a note in short: a letter for each kind, with its text. */
    private fun shape(t: String): List<String> = Md.parseBlocks(t).map { b ->
        when (b) {
            is BCode -> "code ${b.code}"
            is BHead -> "h${b.level} ${b.text}"
            is BHr -> "rule"
            is BQuote -> "quote ${b.text}"
            is BList -> "list " + b.items.joinToString(" / ") { "  ".repeat(it.level) + it.mk + " " + it.text }
            is BPara -> "p ${b.text}"
            is BImage -> "image ${b.images.size}"
            is BTable -> "table ${b.head.joinToString("|")} ${b.rows.size}"
        }
    }

    private fun tags(t: String) = Md.tags(mapOf("a.md" to t)).map { it.tag }

    @Test
    fun codeFencesFollowOneRule() {
        // Both marks work, and the other mark is text inside the block.
        assertEquals(listOf("code # no\n```", "h1 yes"), shape("~~~\n# no\n```\n~~~\n# yes"))
        // A block with four marks holds a line with three.
        assertEquals(listOf("code ```\nx\n```", "p end"), shape("````md\n```\nx\n```\n````\nend"))
        // A closing fence has no text after it.
        assertEquals(listOf("code a\n```js\nb", "p end"), shape("```\na\n```js\nb\n```\nend"))
        // Backticks after the marks make it inline code in a paragraph.
        assertEquals(listOf("p ```npm i```", "p end"), shape("```npm i```\n\nend"))
        // A block without its end goes to the end of the note.
        assertEquals(listOf("p a", "code b\n\n# c"), shape("a\n```\nb\n\n# c"))
        assertEquals(listOf("code ", "code x"), shape("```\n```\n```\nx\n```"))
    }

    @Test
    fun codeInAListItemLosesTheIndentOfItsFence() {
        assertEquals(listOf("list 1. a", "code if x\n  y", "list 2. b"), shape("1. a\n   ```sh\n   if x\n     y\n   ```\n2. b"))
        assertEquals(listOf("list - a", "code x"), shape("- a\n\t~~~\n\tx\n\t~~~"))
        // The fence can follow the marker of the item.
        assertEquals(listOf("list - ", "code let a = 1;", "list - b", "p end"), shape("- ```js\n  let a = 1;\n  ```\n- b\n\nend"))
    }

    @Test
    fun headingsTagsWordsAndTablesReadTheSameCodeBlocks() {
        val a = "~~~\n# no\n#nei\n| a |\n|---|\n~~~\n# yes\n#ja"
        assertEquals(listOf("yes"), Md.headings(a).map { it.text })
        assertEquals(listOf("ja"), tags(a))
        assertEquals(2, Md.words(a))
        val b = "````\n```\n# no\n#nei\n````\nyes #ja"
        assertEquals(0, Md.headings(b).size)
        assertEquals(listOf("ja"), tags(b))
        assertEquals(2, Md.words(b))
        // Inline code with three marks opens no block.
        val c = "```a b``` c\n# yes\n#ja"
        assertEquals(1, Md.headings(c).size)
        assertEquals(listOf("ja"), tags(c))
        assertEquals(5, Md.words(c))
        // A block without its end holds the rest of the note.
        assertEquals(1, Md.words("a\n```\nb c"))
    }

    @Test
    fun aNumberInAParagraphIsText() {
        // Only 1 starts a list under the lines of a paragraph, so a year or a date stays text.
        assertEquals(listOf("p Vi startet i\n2026. Det var kaldt.\n17. mai kom."), shape("Vi startet i\n2026. Det var kaldt.\n17. mai kom."))
        assertEquals(listOf("p Tekst", "list 1. a / 2. b"), shape("Tekst\n1. a\n2. b"))
        assertEquals(listOf("p Tekst", "list - a"), shape("Tekst\n- a"))
        assertEquals(listOf("h1 H", "list 2026. a"), shape("# H\n2026. a"))
        // A number of ten digits is no list number.
        assertEquals(listOf("p 4712345678. a"), shape("4712345678. a"))
    }

    @Test
    fun aNewNumberGoesOnlyToTheItemsOfTheList() {
        fun renumbered(t: String, at: Int): String {
            val sb = StringBuilder(t)
            for (e in Md.renumber(t, at).asReversed()) sb.replace(e.start, e.end, e.num)
            return sb.toString()
        }
        for ((t, at) in listOf(
            // The year is text of the paragraph above the list.
            "Vi startet i\n2026. Det var kaldt.\n1. en\n2. to" to 2,
            // The number is code.
            "1. a\n   ```\n5. x\n   ```\n2. b" to 0,
            "1. a\n   ```\n5. x\n   ```\n2. b" to 2,
            "```\n1. a\n1. b\n```" to 1,
            // Another mark after the number starts another list.
            "1. a\n1) b" to 1,
            // A table ends the list.
            "1. a\n| x |\n|---|\n1. b" to 0,
        )) assertEquals("line $at", t, renumbered(t, at))
        assertEquals("1. a\n   ```\n1. x\n   ```\n2. b", renumbered("1. a\n   ```\n1. x\n   ```\n1. b", 0))
    }

    @Test
    fun aNumberedListCountsOnOverBlankLinesAndIndentedText() {
        assertEquals(listOf("list 1. a", "list 2. b", "p more", "list 3. c"), shape("1. a\n\n1. b\n\n   more\n\n1. c"))
        assertEquals(listOf("list 1. a", "code x", "list 2. b"), shape("1. a\n   ```\n   x\n   ```\n1. b"))
        assertEquals(listOf("list 1. a", "list   1. x", "list   2. y", "list 2. b"), shape("1. a\n\n   1. x\n\n   1. y\n\n1. b"))
        // Text at the start of a line, a heading or another mark ends the list.
        assertEquals(listOf("list 1. a", "p Text", "list 1. b"), shape("1. a\n\nText\n\n1. b"))
        assertEquals(listOf("list 1. a", "h1 H", "list 1. b"), shape("1. a\n# H\n1. b"))
        assertEquals(listOf("list 1. a", "list 1) b"), shape("1. a\n\n1) b"))
        assertEquals(listOf("list 1. a", "list - b", "list 1. c"), shape("1. a\n\n- b\n\n1. c"))
    }

    @Test
    fun enterGoesOnOnlyInAList() {
        // The text after Enter at `|`, as the editor applies it.
        fun enter(note: String): String {
            val at = note.indexOf('|')
            val t = note.replaceFirst("|", "")
            val (text, caret) = Md.continueList(t, at)?.let { (v, c) -> Md.renumberAt(v, c) }
                ?: (t.substring(0, at) + "\n" + t.substring(at) to at + 1)
            return text.substring(0, caret) + "|" + text.substring(caret)
        }
        for ((before, after) in listOf(
            "- a|" to "- a\n- |",
            "- a|b" to "- a\n- |b",
            "  * [x] a|" to "  * [x] a\n  * [ ] |",
            "1) a|\n2) b" to "1) a\n2) |\n3) b",
            "- a\n- |" to "- a\n|",
            // A rule, a line of code and a year in a paragraph are no list items.
            "- - -|" to "- - -\n|",
            "* * *|" to "* * *\n|",
            "```\n- a|\n```" to "```\n- a\n|\n```",
            "~~~\n1. a|\n1. b\n~~~" to "~~~\n1. a\n|\n1. b\n~~~",
            "Vi startet i\n2026. Det|" to "Vi startet i\n2026. Det\n|",
        )) assertEquals(after, enter(before))
    }

    /**
     * The tokens of a text as short tags: `<b>` bold, `<i>` italic, `<s>` strike, `<c>` code, `<a>`
     * link, `<w>` note link, `<img>` image and `<t>` tag.
     */
    private fun html(s: String): String {
        val all = InlineMarks.tokens(s)
        val out = StringBuilder()
        fun walk(from: Int, to: Int, first: Int, last: Int) {
            var at = from
            var i = first
            while (i < last) {
                val t = all[i]
                val next = InlineMarks.inside(all, i)
                out.append(s, at, t.start)
                val tag = when (t.kind) {
                    Tok.ESCAPE -> ""
                    Tok.BOLD -> "b"
                    Tok.ITALIC -> "i"
                    Tok.STRIKE -> "s"
                    Tok.CODE -> "c"
                    Tok.TAG -> "t"
                    Tok.LINK -> "a"
                    Tok.IMAGE -> "img"
                    Tok.WIKI -> "w"
                }
                if (tag.isEmpty()) {
                    out.append(s, t.from, t.to)
                } else {
                    out.append(if (t.url.isEmpty() || t.kind == Tok.TAG) "<$tag>" else "<$tag ${t.url}>")
                    walk(t.from, t.to, i + 1, next)
                    out.append("</$tag>")
                }
                at = t.end
                i = next
            }
            out.append(s, at, to)
        }
        walk(0, s.length, 0, all.size)
        return out.toString()
    }

    private fun sameHtml(vararg cases: Pair<String, String>) {
        for ((text, want) in cases) assertEquals(text, want, html(text))
    }

    @Test
    fun inlineMarksNest() {
        sameHtml(
            "***a***" to "<i><b>a</b></i>",
            "**a *b* c**" to "<b>a <i>b</i> c</b>",
            "*a **b** c*" to "<i>a <b>b</b> c</i>",
            "***a* b**" to "<b><i>a</i> b</b>",
            "***a** b*" to "<i><b>a</b> b</i>",
            "**a __b__ c**" to "<b>a <b>b</b> c</b>",
            "_a **b** c_" to "<i>a <b>b</b> c</i>",
            "~~a **b** c~~" to "<s>a <b>b</b> c</s>",
            "**a ~~b~~**" to "<b>a <s>b</s></b>",
            "*a**b*" to "<i>a**b</i>",
            "**`a*`**" to "<b><c>a*</c></b>",
            "**[[A]] #b**" to "<b><w A>A</w> <t>#b</t></b>",
            // The marks of a paragraph can be on two lines.
            "**a\nb** c" to "<b>a\nb</b> c",
            // The nearest marks pair, and the rest is text.
            "**a *b**" to "*<i>a <i>b</i></i>",
            "**a *b*" to "**a <i>b</i>",
            "*a ~~b* c~~" to "<i>a ~~b</i> c~~",
            "**a" to "**a",
            "a**" to "a**",
        )
    }

    @Test
    fun marksThatAreTextStay() {
        for (text in listOf(
            "snake_case_name", "små_øre_ål", "a__b__c", "2 * 3 * 4", "2 ** 3 ** 4", "*", "a * b", "5*", "** a **", "_ a _", "~~ a ~~", "~a~", "~~~a~~~", "* * *",
            "https://docs.python.org/3/library/__main__.html", "https://x.io/a_b_c?d=*e*", "(http://x.io/_a_)", "[a]", "[a] (b)", "[a]()", "[](b)", "[a](b c)", "[[]]", "[[ ]]", "[[a\nb]]",
            "a#b", "#1", "å#b", "&#38;", "/#a", "``", "`a", "```a``",
        )) assertEquals(text, html(text))
        // Marks beside a letter are marks, also after a colon and before a bracket.
        sameHtml(
            "**Pris:**100 kr" to "<b>Pris:</b>100 kr",
            "ord**(note)**" to "ord<b>(note)</b>",
            "«**sitat**»" to "«<b>sitat</b>»",
            "blå**bær**tur" to "blå<b>bær</b>tur",
            "👍**a**👍" to "👍<b>a</b>👍",
            "**https://x.io/_a_**" to "<b>https://x.io/_a_</b>",
        )
    }

    @Test
    fun aBackslashMakesAMarkText() {
        sameHtml(
            "\\*a\\*" to "*a*",
            "\\_a\\_ \\#b \\[c](d) \\`e\\`" to "_a_ #b [c](d) `e`",
            "\\**a*" to "*<i>a</i>",
            "**a\\***" to "<b>a*</b>",
            "\\\\*a*" to "\\<i>a</i>",
            "[a\\]b](c)" to "<a c>a]b</a>",
            // Only a mark takes the backslash.
            "C:\\temp\\å" to "C:\\temp\\å",
            "a\\" to "a\\",
            "`\\*`" to "<c>\\*</c>",
        )
    }

    @Test
    fun codeSpansEndAtAsManyBackticks() {
        sameHtml(
            "`a`" to "<c>a</c>",
            "``a ` b``" to "<c>a ` b</c>",
            "`` `a` ``" to "<c>`a`</c>",
            "```npm i```" to "<c>npm i</c>",
            "` a `" to "<c>a</c>",
            "` a`" to "<c> a</c>",
            "` `" to "<c> </c>",
            "`a``b`" to "<c>a``b</c>",
            "`**a** [b](c)`" to "<c>**a** [b](c)</c>",
            "**a `b** c`" to "**a <c>b** c</c>",
        )
    }

    @Test
    fun linksTakeEveryAddress() {
        sameHtml(
            "[a](https://x.io)" to "<a https://x.io>a</a>",
            "[Å](https://no.wikipedia.org/wiki/Å) og [à](b/à.md)" to "<a https://no.wikipedia.org/wiki/Å>Å</a> og <a b/à.md>à</a>",
            "[Rust](https://en.wikipedia.org/wiki/Rust_(programming_language)) x" to "<a https://en.wikipedia.org/wiki/Rust_(programming_language)>Rust</a> x",
            "([a](b))" to "(<a b>a</a>)",
            "[a](b \"Title (1)\") c" to "<a b>a</a> c",
            "[a](b 'T') [a](b (T))" to "<a b>a</a> <a b>a</a>",
            "[a](<b c>) [a]( b )" to "<a b c>a</a> <a b>a</a>",
            "[a](b\\)c)" to "<a b)c>a</a>",
            "[a](b_c_d) _e_" to "<a b_c_d>a</a> <i>e</i>",
            // Marks, code and images show in the text of a link. A tag in it is part of the link.
            "[**a** `b` #c](d)" to "<a d><b>a</b> <c>b</c> #c</a>",
            "[![alt](a.png)](b)" to "<a b><img a.png>alt</img></a>",
            "[a [b] c](d)" to "<a d>a [b] c</a>",
            "[a [b](c) d](e)" to "[a <a c>b</a> d](e)",
            "**[a](b)**" to "<b><a b>a</a></b>",
            "*a [b*](c)" to "*a <a c>b*</a>",
            "![a *b*](c.png) ![](d.png) ![a](<e f.png>)" to "<img c.png>a <i>b</i></img> <img d.png></img> <img e f.png>a</img>",
            // Embeds of images, and links to notes.
            "a ![[Photos/cat.jpg|300]] b" to "a <img Photos/cat.jpg>cat</img> b",
            "![[A]] [[A|b]] [[ A ]] [[A|]] [[A\\|b]]" to "!<w A>A</w> <w A>b</w> <w A>A</w> <w A>A</w> <w A>b</w>",
            "[[[A]]]" to "[<w A>A</w>]",
            "[[A]](b)" to "<w A>A</w>(b)",
            "[a [[B]] c](d)" to "[a <w B>B</w> c](d)",
        )
    }

    @Test
    fun tagsTakeLettersOfEveryLanguage() {
        sameHtml(
            "#blåbær, #øl og **#tur/fjell-1**" to "<t>#blåbær</t>, <t>#øl</t> og <b><t>#tur/fjell-1</t></b>",
            "#bla\u030aba\u0301r. _#a_ #日本" to "<t>#bla\u030aba\u0301r</t>. <i><t>#a</t></i> <t>#日本</t>",
        )
        // The list of tags has the tags that the preview draws, and no address or code.
        val note = "#Blåbær #øl **#tur**\n[a](#del) https://x.io/#b `#c` \\#d #e_ #ØL"
        assertEquals(listOf("blåbær", "øl", "tur", "e"), Md.noteTags(note).toList())
        assertEquals(setOf("blåbær", "øl", "tur", "e"), tags(note).toSet())
    }

    @Test
    fun theOutlineShowsHeadingsWithoutMarks() {
        val text = "# my_function_name\n## **Bold** `code_1` [link](https://x.io)\n### See [[Old note|the note]] 2 * 3\n# ![logo](a.png) \\*Site\\*"
        assertEquals(listOf("my_function_name", "Bold code_1 link", "See the note 2 * 3", "logo *Site*"), Md.headings(text).map { it.text })
    }

    @Test
    fun aHeadingLineHasMarksASpaceAndText() {
        for ((line, want) in listOf(
            "# Tittel" to "h1 Tittel",
            "## Tittel ##" to "h2 Tittel",
            "## Tittel ##  " to "h2 Tittel",
            "# C#" to "h1 C#",
            "# a # b" to "h1 a # b",
            "   # Tre" to "h1 Tre",
            "###### Seks" to "h3 Seks",
            "####### Sju" to "p ####### Sju",
            "#tag" to "p #tag",
            "#" to "p #",
            "# " to "h1 ",
            "## ##" to "h2 ",
        )) assertEquals(line, listOf(want), shape(line))
        // Four spaces make no heading, and the outline leaves an empty heading out.
        assertFalse(shape("    # a")[0].startsWith("h"))
        val t = "# \n## En ##\n# C#\n  # To"
        assertEquals(listOf(Heading(2, "En", 1), Heading(1, "C#", 2), Heading(1, "To", 3)), Md.headings(t))
    }

    @Test
    fun aLineOfImagesTakesEveryAddress() {
        fun image(l: String) = Md.imageLine(l)?.joinToString(" ") { "${it.alt}=${it.src}" }
        for ((line, want) in listOf(
            "![x](https://en.wikipedia.org/wiki/File_(1).png)" to "x=https://en.wikipedia.org/wiki/File_(1).png",
            "![Å](bilder/blå.png \"Blå (himmel)\")" to "Å=bilder/blå.png",
            "![](<med mellomrom (1).png>)" to "=med mellomrom (1).png",
            "![a](Bilder/katt%20(1).png) ![[b.jpg]]" to "a=Bilder/katt (1).png b=b.jpg",
            // Other apps write a path with spaces as it is.
            "![a](my cat.png)" to "a=my cat.png",
        )) assertEquals(line, want, image(line))
        for (line in listOf("![a]()", "![a](b.png) x", "![[Note]]", "![a", "![a](b.png")) assertEquals(line, null, image(line))
    }

    @Test
    fun theLinkAtTheCaretNamesANote() {
        fun link(t: String) = Md.linkAt(t.replaceFirst("|", ""), t.indexOf('|'))?.second
        assertEquals("Blåbær", link("se [[Blå|bær]] nå"))
        assertEquals("Åre", link("**se |[[Åre]]** nå"))
        assertEquals("C", link("a\nb [[C]]|"))
        assertEquals(null, link("[[A]] | [[B]]"))
        // A link in code or behind a backslash is text, and an image is no note.
        assertEquals(null, link("`[[|A]]`"))
        assertEquals(null, link("```\n[[|A]]\n```"))
        assertEquals(null, link("\\[[|A]]"))
        assertEquals(null, link("[[|cat.png]]"))
    }

    @Test
    fun marksGoAroundWordsAndComeOffAgain() {
        for ((f, before, after) in listOf(
            // Italic in bold comes off again. The marks can be inside each other.
            Triple(Fmt.ITALIC, "**|word|**", "***|word|***"),
            Triple(Fmt.ITALIC, "***|word|***", "**|word|**"),
            Triple(Fmt.BOLD, "***|word|***", "*|word|*"),
            Triple(Fmt.ITALIC, "|***word***|", "|**word**|"),
            Triple(Fmt.BOLD, "|***word***|", "|*word*|"),
            Triple(Fmt.STRIKE, "~~**|a|**~~", "**|a|**"),
            Triple(Fmt.BOLD, "__|a|__", "|a|"),
            Triple(Fmt.ITALIC, "_|a|_", "|a|"),
            // Two bold words in the selection are not one bold text.
            Triple(Fmt.BOLD, "|**a** b **c**|", "**|**a** b **c**|**"),
            Triple(Fmt.BOLD, "**|**a** b **c**|**", "|**a** b **c**|"),
            // The spaces around the words stay outside of the marks.
            Triple(Fmt.BOLD, "a| word |b", "a **|word|** b"),
            Triple(Fmt.BOLD, "a| |b", "a| |b"),
            // Code with a backtick gets more of them.
            Triple(Fmt.CODE, "|a`b|", "``|a`b|``"),
            Triple(Fmt.CODE, "``|a`b|``", "|a`b|"),
            Triple(Fmt.CODE, "|`a|", "`` |`a| ``"),
            Triple(Fmt.CODE, "`` |`a| ``", "|`a|"),
            // Marks that Markdown does not read come off too.
            Triple(Fmt.BOLD, "a**|\"b\"|**c", "a|\"b\"|c"),
            // Marks alone are no words.
            Triple(Fmt.BOLD, "a |*| b", "a |*| b"),
        )) assertEquals("$f $before", after, act(before, f))
    }

    @Test
    fun marksGoAroundTheTextOfEachLine() {
        for ((f, before, after) in listOf(
            Triple(Fmt.BOLD, "|- a\n- b|", "- |**a**\n- **b**|"),
            Triple(Fmt.BOLD, "- |**a**\n- **b**|", "- |a\n- b|"),
            Triple(Fmt.BOLD, "|a\n\nb|", "|**a**\n\n**b**|"),
            Triple(Fmt.BOLD, "|**a**\nb|", "|**a**\n**b**|"),
            Triple(Fmt.ITALIC, "|> sitat|", "> *|sitat|*"),
            Triple(Fmt.BOLD, "|## Tittel|", "## **|Tittel|**"),
            Triple(Fmt.STRIKE, "|1. [x] a|", "1. [x] ~~|a|~~"),
            // Code, images and rules stay as they are.
            Triple(Fmt.BOLD, "|a\n![x](y.png)\n---\nb|", "|**a**\n![x](y.png)\n---\n**b**|"),
            Triple(Fmt.ITALIC, "|a\n```\nx\n```\nb|", "|*a*\n```\nx\n```\n*b*|"),
            Triple(Fmt.BOLD, "|![x](y.png)|", "|![x](y.png)|"),
            Triple(Fmt.BOLD, "```\n|x|\n```", "```\n**|x|**\n```"),
        )) assertEquals("$f $before", after, act(before, f))
        // The cells of a table, one by one.
        val t = "| a | b |\n|---|---|\n| c |  |"
        assertEquals("| **a** | **b** |\n|---|---|\n| **c** |  |", Format.apply(t, 0, t.length, Fmt.BOLD).applyTo(t))
    }

    @Test
    fun theSecondPressEndsTheMarkedWords() {
        for ((f, before, after) in listOf(
            Triple(Fmt.BOLD, "**ord|**", "**ord**|"),
            Triple(Fmt.BOLD, "**ord |**", "**ord** |"),
            Triple(Fmt.ITALIC, "*ord|*", "*ord*|"),
            Triple(Fmt.STRIKE, "- ~~to ord|~~", "- ~~to ord~~|"),
            Triple(Fmt.CODE, "`kode|`", "`kode`|"),
            Triple(Fmt.BOLD, "***ord|***", "***ord**|*"),
            Triple(Fmt.ITALIC, "***ord|***", "***ord***|"),
            // Empty marks come and go.
            Triple(Fmt.BOLD, "|", "**|**"),
            Triple(Fmt.BOLD, "**|**", "|"),
            Triple(Fmt.ITALIC, "**|**", "***|***"),
            Triple(Fmt.BOLD, "***|***", "*|*"),
            Triple(Fmt.ITALIC, "***|***", "**|**"),
            Triple(Fmt.ITALIC, "**ord|**", "**ord*|***"),
            // The marks go after the marker of an item.
            Triple(Fmt.BOLD, "|- a", "- **|**a"),
            Triple(Fmt.ITALIC, "#| a", "# *|*a"),
        )) assertEquals("$f $before", after, act(before, f))
    }

    @Test
    fun aCodeBlockHasItsFencesOnTheirOwnLines() {
        for ((f, before, after) in listOf(
            Triple(Fmt.CODE, "a\n|b\nc\n|d", "a\n```\n|b\nc|\n```\nd"),
            Triple(Fmt.CODE, "x |y\nz| w", "x \n```\n|y\nz|\n```\n w"),
            Triple(Fmt.CODE, "  |a\n  b|", "```\n|  a\n  b|\n```"),
            Triple(Fmt.CODE, "|a\n|", "```\n|a|\n```\n"),
            // The second press takes the block away.
            Triple(Fmt.CODE, "a\n```\n|b\nc|\n```\nd", "a\n|b\nc|\nd"),
            Triple(Fmt.CODE, "|```js\nb\n```|", "|b|"),
            Triple(Fmt.CODE, "```\n|b|\n```", "|b|"),
            Triple(Fmt.CODE, "```\n|b|\nc\n```", "```\n`|b|`\nc\n```"),
            // A longer fence holds a shorter one.
            Triple(Fmt.CODE, "|a\n```\nb\n```|", "````\n|a\n```\nb\n```|\n````"),
            Triple(Fmt.CODE, "````\n|a\n```\nb\n```|\n````", "|a\n```\nb\n```|"),
        )) assertEquals("$f $before", after, act(before, f))
    }

    @Test
    fun aLinkKeepsItsTextAndItsAddress() {
        for ((f, before, after) in listOf(
            // Only one whole address is the address of the link.
            Triple(Fmt.LINK, "|https://x.io is nice|", "[https://x.io is nice](|url|)"),
            Triple(Fmt.LINK, "|https://en.wikipedia.org/wiki/Rust_(programming_language)|", "[|](https://en.wikipedia.org/wiki/Rust_(programming_language))"),
            Triple(Fmt.LINK, "|https://x.io/a)|", "[|](<https://x.io/a)>)"),
            Triple(Fmt.LINK, "a| docs |b", "a [docs](|url|) b"),
            Triple(Fmt.LINK, "|[1]|", "[\\[1\\]](|url|)"),
            Triple(Fmt.LINK, "|a [b] c|", "[a [b] c](|url|)"),
            Triple(Fmt.LINK, "|C:\\a\\|", "[C:\\a\\\\](|url|)"),
            Triple(Fmt.LINK, "|a\nb|", "[a\nb](|url|)"),
            // The second press gives the text back.
            Triple(Fmt.LINK, "[docs](|url|)", "|docs|"),
            Triple(Fmt.LINK, "[|docs|](https://x.io)", "|docs|"),
            Triple(Fmt.LINK, "|[docs](https://x.io)|", "|docs|"),
            Triple(Fmt.LINK, "[\\[1\\]](|url|)", "|[1]|"),
            Triple(Fmt.LINK, "[a\nb](|url|)", "|a\nb|"),
            Triple(Fmt.LINK, "[|](url)", "|"),
            Triple(Fmt.LINK, "[|](<https://x.io/a)>)", "|https://x.io/a)|"),
            Triple(Fmt.WIKI, "a| Plan |b", "a [[|Plan|]] b"),
            Triple(Fmt.WIKI, "|[[Plan]]|", "|Plan|"),
            Triple(Fmt.WIKI, "[[|]]", "|"),
        )) assertEquals("$f $before", after, act(before, f))
    }

    @Test
    fun lineMarksKeepTheIndentAndTheText() {
        for ((f, before, after) in listOf(
            // Items stay at their level.
            Triple(Fmt.BULLET, "- a\n  - |b", "- a\n  |b"),
            Triple(Fmt.NUMBER, "- a\n  - |b", "- a\n  1. |b"),
            Triple(Fmt.TASK, "  - |b", "  - [ ] |b"),
            Triple(Fmt.BULLET, "  |b", "  - |b"),
            Triple(Fmt.HEADING, "  - |b", "# |b"),
            Triple(Fmt.HEADING, "   |b", "# |b"),
            Triple(Fmt.BULLET, "|1. a\n   1. b\n   2. c\n2. d|", "|- a\n   - b\n   - c\n- d|"),
            Triple(Fmt.NUMBER, "|- a\n   - b\n   - c\n- d|", "|1. a\n   1. b\n   2. c\n2. d|"),
            // Every marker counts.
            Triple(Fmt.NUMBER, "1) |a", "|a"),
            Triple(Fmt.BULLET, "1) |a", "- |a"),
            Triple(Fmt.TASK, "* [x] |a", "|a"),
            Triple(Fmt.TASK, "1. [ ] |a", "|a"),
            Triple(Fmt.BULLET, "* [x] |a", "- |a"),
            Triple(Fmt.BULLET, "-   |a", "|a"),
            Triple(Fmt.BULLET, "+ |a", "|a"),
            // A quote becomes a list, and a list in a quote stays in it.
            Triple(Fmt.BULLET, "> |a", "- |a"),
            Triple(Fmt.HEADING, ">|a", "# |a"),
            Triple(Fmt.BULLET, "> - |a", "> |a"),
            Triple(Fmt.NUMBER, "> - |a", "> 1. |a"),
            Triple(Fmt.QUOTE, "> - |a", "- |a"),
            Triple(Fmt.QUOTE, ">> |a", "> |a"),
            Triple(Fmt.QUOTE, ">|a", "|a"),
            Triple(Fmt.QUOTE, "|a\n\nb|", "|> a\n\n> b|"),
            // A year in a paragraph is text, and stays.
            Triple(Fmt.BULLET, "Vi startet i\n20|26. Det", "Vi startet i\n- 20|26. Det"),
            Triple(Fmt.HEADING, "Vi startet i\n20|26. Det", "Vi startet i\n# 20|26. Det"),
            // The caret stays in the text of the line.
            Triple(Fmt.TASK, "|- a", "- [ ] |a"),
            Triple(Fmt.BULLET, "|- [ ] a", "- |a"),
            Triple(Fmt.BULLET, "|", "- |"),
            Triple(Fmt.TASK, "a\n|", "a\n- [ ] |"),
            Triple(Fmt.BULLET, "|- a\n|b", "|a|\nb"),
        )) assertEquals("$f $before", after, act(before, f))
    }

    /** Random numbers from a fixed seed, so a failure comes back on each run. */
    private class Rng(private var x: Long) {
        fun below(n: Int): Int {
            x = x xor (x shl 13)
            x = x xor (x ushr 7)
            x = x xor (x shl 17)
            return java.lang.Long.remainderUnsigned(x, n.toLong()).toInt()
        }

        fun pick(of: List<String>): String = of[below(of.size)]

        /** Up to 11 pieces: marks of Markdown and HTML, letters of 1 to 4 bytes and line breaks. */
        fun text(): String = List(below(12)) { pick(PIECES) }.joinToString("")

        /** A place between two letters. */
        fun place(t: String): Int {
            val i = below(t.length + 1)
            return if (i in 1 until t.length && t[i].isLowSurrogate()) i - 1 else i
        }
    }

    @Test
    fun everyToolbarActionGoesOnAndOff() {
        val r = Rng(20_261_222)
        repeat(500) {
            // Random marks: each edit is right, whatever it does.
            val t = r.text()
            val a = r.place(t)
            val b = r.place(t)
            for (f in Fmt.entries) {
                val e = Format.apply(t, a, b, f)
                val new = e.applyTo(t)
                for (at in listOf(e.selStart, e.selEnd)) assertFalse("$f $t", at in 1 until new.length && new[at].isLowSurrogate())
                assertTrue("$f $t", e.selStart in 0..e.selEnd && e.selEnd <= new.length)
            }
        }
        fun twice(text: String, a: Int, b: Int, f: Fmt, presses: Int): String {
            var e = FmtEdit(0, 0, "", a, b)
            var t = text
            repeat(presses) {
                e = Format.apply(t, e.selStart, e.selEnd, f)
                t = e.applyTo(t)
            }
            return t
        }
        repeat(300) {
            // Words in lines of one type: the second press gives the text back.
            val mark = r.pick(listOf("", "", "- ", "  - ", "1. ", "- [ ] ", "> ", "## "))
            val words = listOf("ord", "blåbær", "Ø", "5", "🙂", "👩🏽\u200d💻", "a\u030a", "snake_case", "C#", "2.5", "e-post", "«ja»")
            val lines = List(1 + r.below(3)) { mark + List(1 + r.below(4)) { r.pick(words) }.joinToString(" ") }
            val t = lines.joinToString(r.pick(listOf("\n", "\n\n")))
            for (f in listOf(Fmt.BOLD, Fmt.ITALIC, Fmt.STRIKE)) assertEquals("$f", t, twice(t, mark.length, t.length, f, 2))
            if (lines.size > 1) assertEquals(t, twice(t, 0, t.length, Fmt.CODE, 2))
            // A part of the first line, from any place to any place.
            val ln = lines[0].substring(mark.length)
            val a = mark.length + r.place(ln)
            val b = mark.length + r.place(ln)
            // A `_` at the end of the selection can become a mark beside the new one.
            val own = t.substring(minOf(a, b), maxOf(a, b)).trim()
            if (!own.startsWith("_") && !own.endsWith("_")) {
                for (f in listOf(Fmt.BOLD, Fmt.ITALIC, Fmt.STRIKE, Fmt.LINK, Fmt.WIKI)) assertEquals("$f from $a to $b", t, twice(t, a, b, f, 2))
            }
            for (f in listOf(Fmt.BULLET, Fmt.NUMBER, Fmt.TASK, Fmt.QUOTE)) {
                assertEquals("$f in $t", twice(t, a, t.length, f, 1), twice(t, a, t.length, f, 3))
                if (mark.isEmpty()) assertEquals("$f", t, twice(t, a, t.length, f, 2))
            }
            if (mark.isEmpty()) assertEquals(t, twice(t, a, t.length, Fmt.HEADING, 4))
        }
    }

    private companion object {
        val PIECES = listOf(
            "*", "**", "***", "_", "__", "~~", "~", "`", "``", "```", "~~~", "[", "]", "(", ")", "[[", "]]", "](", "|", "\\", "!", "\"", "#", "# ", "## ", "> ", ">", "- ", "* ", "+ ", "1. ", "3) ", "2026. ", "[ ] ", "[x] ",
            "---", "|---|---|", "| a | b |", "\n", "\n", "\n", "\n\n", "\r\n", " ", " ", "  ", "\t", "a", "ord", "blåbær", "Ø", "€", "🙂", "👩🏽\u200d💻", "a\u030a", "İ", "ẞ", "#tag", "[[Note|n]]", "![a](b.png)",
            "https://x.io/a_(b)", "http://", ".", ",", "&amp;", "<b>", "</b>", "<p>", "<li>", "<td>", "<a href=\"x\">", "\u00a0",
        )
    }
}
