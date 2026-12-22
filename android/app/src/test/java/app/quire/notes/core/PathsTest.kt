package app.quire.notes.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PathsTest {
    @Test
    fun aTypedPathIsAFolderAndAName() {
        assertEquals("" to "Plan", Paths.split("Plan"))
        assertEquals("Drafts/Old" to "Blåbær 🫐", Paths.split(" /Drafts/ Old / Blåbær 🫐.md "))
        assertEquals("Drafts" to "What- now", Paths.split("Drafts/What: now.MD"))
        assertEquals("a-b" to "c-d", Paths.split("a\\b/c\\d"))
        assertEquals("" to "v1.2", Paths.split("v1.2"))
    }

    @Test
    fun aPathNeverLeavesTheFolder() {
        assertEquals("" to "Plan", Paths.split("../../Plan"))
        assertEquals("Drafts" to "Plan", Paths.split("Drafts/./../Plan"))
        assertEquals("" to "Drafts", Paths.split("Drafts/.."))
        for (none in listOf("", " ", "/", "..", ".md", "../.md")) assertNull(none, Paths.split(none))
    }

    @Test
    fun aNameThatQuireOrTheDiskDoesNotTakeIsRefused() {
        val dot = "Quire hides notes that start with a dot. Pick another name."
        assertEquals(dot, Paths.refusal(".plan.md", "notes"))
        assertEquals(dot, Paths.refusal("Drafts/.old/Plan.md", "notes"))
        assertEquals("Quire hides folders that start with a dot. Pick another name.", Paths.refusal("Drafts/.old", "folders"))
        assertEquals("Quire hides folders named node_modules. Pick another name.", Paths.refusal("node_modules/Plan.md", "notes"))
        // A disk takes 255 bytes for a name, and "å" is two bytes.
        assertNull(Paths.refusal("Mål/" + "å".repeat(126) + ".md", "notes"))
        assertEquals("This name is too long. Pick a shorter name.", Paths.refusal("å".repeat(127) + ".md", "notes"))
        for (good in listOf("Drafts/v1.2 ... done.md", "node_modules.md", "Plan..md", "")) assertNull(good, Paths.refusal(good, "notes"))
    }

    @Test
    fun aTypedNameCanEndInMd() {
        assertEquals("Idea", Paths.noteName(" Idea.md "))
        assertEquals("What- now", Paths.noteName("What: now .MD"))
        assertEquals(".md", Paths.noteName(".md"))
        assertEquals("", Paths.noteName("  "))
    }

    @Test
    fun aCutNeverSplitsACharacter() {
        assertEquals("aå", Paths.cut("aå🙂b", 6))
        assertEquals("aå🙂", Paths.cut("aå🙂b", 7))
        assertEquals("", Paths.cut("🙂", 3))
        assertEquals("", Paths.cut("abc", -5))
    }

    @Test
    fun aFolderKeepsItsLetters() {
        val have = listOf("journal", "Work", "Work/Årlig")
        assertEquals("journal", Paths.spelled("Journal", have))
        assertEquals("Work/Årlig/Nytt", Paths.spelled("work/årlig/Nytt", have))
        assertEquals("Work", Paths.spelled("Work", have))
        assertEquals("New/One", Paths.spelled("New/One", have))
        assertEquals("", Paths.spelled("", have))
        // On a disk that knows both, each one is itself.
        assertEquals("Journal", Paths.spelled("Journal", have + "Journal"))
    }

    @Test
    fun takenLooksPastTheLetterCase() {
        assertTrue(Paths.taken("IDEAS.md", listOf("ideas.md")))
        assertTrue(Paths.taken("Økt.md", listOf("økt.md")))
        assertFalse(Paths.taken("ideas 2.md", listOf("ideas.md")))
    }

    @Test
    fun aLinkOpensTheNoteAlsoWhenItsFileCantHaveThatName() {
        val names = Md.buildNames(listOf("What- now.md", "Turer/Hva nå_.md", "Plan.md"))
        assertEquals("Plan.md", Paths.note(names, " plan "))
        assertEquals("Plan.md", Paths.note(names, "Plan.md"))
        assertEquals("What- now.md", Paths.note(names, "What: now"))
        assertEquals("Turer/Hva nå_.md", Paths.note(names, "Hva nå?"))
        assertEquals("Turer/Hva nå_.md", Paths.note(names, "Turer/Hva nå?"))
        assertNull(Paths.note(names, "Work/Hva nå?"))
        // A "/" at the start means the notes folder itself.
        assertEquals("Plan.md", Paths.note(names, "/Plan"))
        assertEquals("Turer/Hva nå_.md", Paths.note(names, "/turer/hva nå?"))
        assertNull(Paths.note(names, "/Hva nå?"))
        assertNull(Paths.note(names, "Hva"))
        // A note that has the exact name comes first.
        assertEquals("Hva nå?.md", Paths.note(names + ("hva nå?" to "Hva nå?.md"), "Hva nå?"))
    }
}
