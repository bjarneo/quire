package app.quire.notes.state

import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.File

/** Notes in a folder on the storage of the phone, which gives some files another name. */
class PhoneFolderTest : AppTest() {
    private fun rename(to: String) {
        vm.startRename()
        vm.renameVal = TextFieldValue(to)
        vm.commitRename()
        settle()
    }

    @Test
    fun aNewNoteShowsTheNameThatItsFileHas() {
        pick("Notes", "Index.md" to "[[Hva nå?]]")
        repeat(2) {
            vm.openLink("Hva nå?")
            settle()
        }
        assertEquals("Hva nå_.md", vm.active)
        assertEquals("# Hva nå?\n\n", vm.editor.text)
        type("# Hva nå?\n\nblåbær")
        pass(500)
        assertEquals(listOf("Hva nå_.md", "Index.md"), all("sdcard/Notes"))
        assertEquals("# Hva nå?\n\nblåbær", disk("sdcard/Notes", "Hva nå_.md"))
        rename("Når: 10|30?")
        assertEquals("Når- 10_30_.md", vm.active)
        assertEquals(listOf("Index.md", "Når- 10_30_.md"), all("sdcard/Notes"))
        assertNull(vm.notice)
    }

    @Test
    fun aNewNoteStaysAwayFromTheFileOfAnotherApp() {
        pick("Notes", "Index.md" to "index")
        File(dir, "sdcard/Notes/Plan.md").writeText("from another app")
        slowDisk {
            vm.newNote("Plan")
            type("# Plan\n\nmine")
            // The words wait until the file is there. Another file would be a second note.
            MainQueue.pass(600) { MainQueue.run() }
        }
        settle()
        assertEquals("Plan (1).md", vm.active)
        assertEquals("# Plan\n\nmine", vm.editor.text)
        assertEquals(TextRange(12), vm.editor.selection)
        assertEquals(listOf("Index.md", "Plan (1).md", "Plan.md"), all("sdcard/Notes"))
        assertEquals("# Plan\n\nmine", disk("sdcard/Notes", "Plan (1).md"))
        assertEquals("from another app", disk("sdcard/Notes", "Plan.md"))
    }

    @Test
    fun aNewNoteCanGetItsNameBeforeItsFileIsThere() {
        pick("Notes", "Index.md" to "index")
        slowDisk {
            vm.newNote()
            vm.renameVal = TextFieldValue("Blåbær")
            vm.commitRename()
            type("saft")
            MainQueue.pass(600) { MainQueue.run() }
        }
        settle()
        assertEquals("Blåbær.md", vm.active)
        assertEquals(listOf("Blåbær.md", "Index.md"), all("sdcard/Notes"))
        assertEquals("saft", disk("sdcard/Notes", "Blåbær.md"))
    }

    @Test
    fun aNameCanChangeOnlyItsLetterCase() {
        pick("Notes", "ideas.md" to "en", "Index.md" to "[[ideas]]")
        vm.openFile("ideas.md")
        rename("Ideas")
        assertEquals("Ideas.md", vm.active)
        type("to")
        pass(500)
        assertEquals(listOf("Ideas.md", "Index.md"), all("sdcard/Notes"))
        assertEquals("to", disk("sdcard/Notes", "Ideas.md"))
        assertEquals("[[Ideas]]", disk("sdcard/Notes", "Index.md"))
    }

    @Test
    fun theTextOfANoteThatAnotherAppDeletedGoesToANewFile() {
        pick("Notes", "Old/A.md" to "a")
        vm.openFile("Old/A.md")
        File(dir, "sdcard/Notes/Old").deleteRecursively()
        type("a, blåbær")
        pass(500)
        assertNull(vm.notice)
        assertEquals("a, blåbær", disk("sdcard/Notes", "Old/A.md"))
    }

    @Test
    fun aNewFolderShowsTheNameThatItHas() {
        pick("Notes", "Index.md" to "index")
        File(dir, "sdcard/Notes/turer").mkdirs()
        for (n in listOf("Turer", "Hva?")) {
            vm.startNewFolder("")
            vm.newFolderName = TextFieldValue(n)
            vm.commitNewFolder()
            settle()
        }
        assertEquals(setOf("Hva_", "turer"), vm.folders)
    }
}
