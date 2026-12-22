package app.quire.notes.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import app.quire.notes.core.Themes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The syntax colours and the decorations of source mode. */
class HighlightTest {
    private val c = QColors.of(Themes.PAPER)

    private fun hl(t: String) = Highlighter.highlight(t, c, emptyMap(), null, null)

    /** The styles of the first [mark] in the text. */
    private fun stylesOf(t: String, mark: String): List<SpanStyle> {
        val at = t.indexOf(mark)
        return hl(t).text.spanStyles.filter { it.start == at && it.end == at + mark.length }.map(AnnotatedString.Range<SpanStyle>::item)
    }

    @Test
    fun markersInPlainTextHaveOnlyAColour() {
        // A font span in each marker makes every layout of a long note slow.
        val plain = listOf(SpanStyle(color = c.mark))
        assertEquals(plain, stylesOf("Some **bold** text", "**"))
        assertEquals(plain, stylesOf("Some `code`", "`"))
        assertEquals(plain, stylesOf("See [[Note]]", "[["))
        assertEquals(plain, stylesOf("See [a link](https://example.com)", "["))
        assertEquals(plain, stylesOf("| a |\n|---|\n| 1 |", "|"))
    }

    @Test
    fun markersInAHeadingAndAQuoteAreNotBoldOrItalic() {
        val head = stylesOf("# A `code` heading", "`").single()
        assertEquals(FontWeight.W400, head.fontWeight)
        val quote = stylesOf("> A `code` quote", "`").single()
        assertEquals(FontStyle.Normal, quote.fontStyle)
        assertEquals(c.mark, quote.color)
    }

    @Test
    fun onlyTheDecorationsNearTheViewAreDrawn() {
        val decos = listOf(0 to 4, 10 to 14, 20 to 24, 30 to 30).map { (a, b) -> Deco(a, b, Color.Red, DecoKind.Box) }
        fun at(a: Int, b: Int) = decosIn(decos, a, b).map { it.start }
        assertEquals(listOf(10, 20), at(8, 28))
        // A decoration that starts before the view or ends after it still shows a part.
        assertEquals(listOf(10, 20), at(12, 22))
        assertTrue(at(15, 19).isEmpty())
        // The background of an empty last code line starts and ends at the end of the text.
        assertEquals(listOf(30), at(26, 30))
        assertEquals(4, at(0, 30).size)
    }
}
