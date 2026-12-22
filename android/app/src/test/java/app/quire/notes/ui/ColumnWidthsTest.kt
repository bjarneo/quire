package app.quire.notes.ui

import org.junit.Assert.assertEquals
import org.junit.Test

/** The columns of a table in the preview. desktop/src/ui/preview.rs has the same cases. */
class ColumnWidthsTest {
    private fun widths(natural: List<Int>, fit: List<Int>, avail: Int) =
        columnWidths(natural.toIntArray(), fit.toIntArray(), avail).toList()

    @Test fun onlyTheLongColumnsOfATableWrap() {
        // All of it fits.
        assertEquals(listOf(100, 50), widths(listOf(100, 50), listOf(20, 20), 200))
        // A name wraps, and the size and the date beside it do not.
        assertEquals(listOf(323, 113, 171), widths(listOf(336, 113, 171), listOf(158, 78, 138), 607))
        // Long columns share the room.
        assertEquals(listOf(300, 300, 90), widths(listOf(2000, 400, 90), listOf(60, 60, 40), 690))
        // A long word takes room from the other columns.
        assertEquals(listOf(350, 125, 125), widths(listOf(400, 200, 200), listOf(350, 60, 60), 600))
        // The words alone are too wide, so the table scrolls.
        assertEquals(listOf(380, 250), widths(listOf(400, 300), listOf(380, 250), 600))
        assertEquals(emptyList<Int>(), widths(emptyList(), emptyList(), 600))
    }
}
