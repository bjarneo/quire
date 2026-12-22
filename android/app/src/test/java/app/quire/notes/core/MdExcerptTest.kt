package app.quire.notes.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The words that a search result shows around a match. The desktop app cuts them the same way. */
class MdExcerptTest {
    private fun excerpt(ln: String, word: String): Triple<String, String, String> {
        val at = ln.indexOf(word)
        return Md.excerpt(ln, at, at + word.length)
    }

    @Test
    fun aShortLineStaysWhole() {
        assertEquals(Triple("keep ", "fast", " notes"), excerpt("keep fast notes", "fast"))
        assertEquals(Triple("", "fast", ""), excerpt("fast", "fast"))
    }

    @Test
    fun aCutFallsBetweenTwoWords() {
        val ln = "Software stays fast when it does less, and the simplest way to do less is to keep your work in a format that needs no software at all. A Markdown file is readable in any editor written in the last forty years, and it stays readable."
        val (pre, match, post) = excerpt(ln, "software")
        assertEquals("software", match)
        assertEquals("…in a format that needs no ", pre)
        assertTrue(post, post.startsWith(" at all.") && post.endsWith("…"))
        assertTrue("the end is a whole word: $post", ln.contains(post.removeSuffix("…") + " "))
    }

    @Test
    fun aLongWordAndAnEmojiAreNotCutInHalf() {
        val long = "x".repeat(60) + "😀".repeat(40) + "fast" + "😀".repeat(80)
        for (shift in 0..3) {
            val (pre, match, post) = excerpt("a".repeat(shift) + long, "fast")
            assertEquals("fast", match)
            assertFalse(pre, pre.removePrefix("…").first().isLowSurrogate())
            assertFalse(post, post.removeSuffix("…").last().isHighSurrogate())
        }
        // A place outside the line gives an empty match, not a crash.
        assertEquals("", Md.excerpt("abc", 9, 12).second)
    }
}
