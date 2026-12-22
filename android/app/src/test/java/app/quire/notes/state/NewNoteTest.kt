package app.quire.notes.state

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.time.LocalDate

/** Where a new note goes: from the button, a link, the quick switcher and today's journal entry. */
class NewNoteTest : AppTest() {
    private fun create(q: String) {
        vm.openPalette("files")
        vm.setPaletteQuery(q)
        val last = vm.palData()!!.items.last()
        assertEquals("Create note “$q”", last.segs.joinToString("") { it.t })
        last.run()
        settle()
    }

    @Test
    fun aLinkWithAFolderMakesTheNoteInThatFolderOnce() {
        open("Notes", "Index.md" to "[[Turer/Oslo på ski]]")
        repeat(2) {
            vm.openLink("Turer/Oslo på ski")
            settle()
        }
        assertEquals(listOf("Index.md", "Turer/Oslo på ski.md"), all("Notes"))
        assertEquals("Turer/Oslo på ski.md", vm.active)
        assertEquals("# Oslo på ski\n\n", vm.editor.text)
        assertEquals("Turer/Oslo på ski.md", vm.names["turer/oslo på ski"])
    }

    @Test
    fun aLinkWithACharacterThatNoFileNameHasOpensItsNoteAgain() {
        open("Notes", "Index.md" to "[[What: now]]")
        repeat(3) {
            vm.openLink("What: now")
            settle()
        }
        assertEquals(listOf("Index.md", "What- now.md"), all("Notes"))
        assertEquals("What- now.md", vm.active)
    }

    @Test
    fun aLinkWithTheExtensionOpensTheNote() {
        open("Notes", "Plan.md" to "plan")
        vm.openLink("Plan.md|the plan")
        settle()
        assertEquals("Plan.md", vm.active)
        vm.openLink("Drafts/Ny.md")
        settle()
        assertEquals(listOf("Drafts/Ny.md", "Plan.md"), all("Notes"))
    }

    @Test
    fun aTypedPathNeverLeavesTheNotesFolder() {
        open("Notes", "Plan.md" to "plan")
        create("../Outside")
        create("Drafts/./../Idea")
        assertEquals(listOf("Drafts/Idea.md", "Outside.md", "Plan.md"), all("Notes"))
        assertFalse(File(dir, "Outside.md").exists())
        assertEquals("Drafts/Idea.md", vm.active)
    }

    @Test
    fun aHiddenNameIsRefused() {
        open("Notes", "Plan.md" to "plan")
        for (q in listOf(".plan", "Drafts/.plan", ".drafts/Plan")) {
            vm.notice = null
            create(q)
            assertTrue(q, vm.notice!!.startsWith("Quire hides"))
        }
        vm.openLink(".plan")
        settle()
        assertEquals(listOf("Plan.md"), all("Notes"))
        assertEquals(setOf("Plan.md"), vm.files.keys)
        assertEquals(emptySet<String>(), vm.folders)
    }

    @Test
    fun aNameThatDiffersOnlyInItsCaseIsTaken() {
        // On a phone both names are one file.
        open("Notes", "ideas.md" to "one", "reiser/oslo.md" to "")
        vm.newNote("Ideas")
        settle()
        assertEquals("Ideas 2.md", vm.active)
        assertEquals("one", disk("Notes", "ideas.md"))
        // The folder that is there takes the note, whatever case the link has.
        vm.openLink("Reiser/Bergen")
        settle()
        assertEquals("reiser/Bergen.md", vm.active)
        assertEquals(setOf("reiser"), vm.folders)
    }

    @Test
    fun todaysEntryGoesToTheJournalFolderThatIsThere() {
        open("Notes", "journal/2020-01-01.md" to "old")
        vm.openToday()
        settle()
        val p = "journal/${LocalDate.now()}.md"
        assertEquals(p, vm.active)
        assertEquals(setOf("journal"), vm.folders)
        assertTrue(disk("Notes", p)!!.endsWith("#journal\n\n"))
        type(vm.editor.text + "I dag")
        pass(500)
        vm.openToday()
        settle()
        assertTrue(vm.editor.text.endsWith("I dag"))
        assertEquals(2, all("Notes").size)
    }

    @Test
    fun theQuickSwitcherOffersNoNoteThatIsThere() {
        open("Notes", "Plan.md" to "", "Drafts/What- now.md" to "")
        for (q in listOf("plan", "Plan.md", "Drafts/What- now", "drafts/what: now", "/Plan", "What: now")) {
            vm.openPalette("files")
            vm.setPaletteQuery(q)
            assertFalse(q, vm.palData()!!.items.any { it.sub == "new" })
        }
        create("Plan/Plan")
        assertEquals("Plan/Plan.md", vm.active)
        create("Ny.md")
        assertEquals("Ny.md", vm.active)
    }

    @Test
    fun twoQuickNewNotesAreTwoNotes() {
        open("Notes")
        slowDisk {
            vm.newNote()
            vm.newNote()
        }
        settle()
        assertEquals(listOf("Untitled 2.md", "Untitled.md"), all("Notes"))
        assertEquals("Untitled 2.md", vm.active)
        assertTrue(vm.renaming)
    }
}
