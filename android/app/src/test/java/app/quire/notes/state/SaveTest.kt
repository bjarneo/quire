package app.quire.notes.state

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Saves, and what happens to the text when the disk does not take it. */
class SaveTest : AppTest() {
    private fun writable(vault: String, on: Boolean) {
        File(dir, vault).walkTopDown().forEach { it.setWritable(on) }
    }

    @Test
    fun aNoteIsSavedHalfASecondAfterTheLastKeyAndWhenTheAppLeavesTheScreen() {
        open("Notes", "A.md" to "one")
        vm.openFile("A.md")
        type("one two")
        pass(499)
        assertEquals("one", disk("Notes", "A.md"))
        pass(1)
        assertEquals("one two", disk("Notes", "A.md"))
        type("one two three")
        vm.onPause()
        settle()
        assertEquals("one two three", disk("Notes", "A.md"))
    }

    @Test
    fun aNoteThatCouldNotBeSavedIsSavedWithTheNextSave() {
        open("Notes", "A.md" to "one", "B.md" to "b")
        vm.openFile("A.md")
        writable("Notes", false)
        type("one two")
        pass(500)
        assertTrue(vm.notice, vm.notice!!.startsWith("Could not save A."))
        assertEquals("one", disk("Notes", "A.md"))

        writable("Notes", true)
        vm.openFile("B.md")
        type("b, blåbær")
        pass(500)
        assertEquals("b, blåbær", disk("Notes", "B.md"))
        assertEquals("one two", disk("Notes", "A.md"))
    }

    @Test
    fun aNoteThatCouldNotBeSavedKeepsItsTextWhenTheAppComesBack() {
        open("Notes", "A.md" to "one")
        vm.onResume()
        vm.openFile("A.md")
        writable("Notes", false)
        type("one two")
        pass(500)
        vm.onPause()
        settle()
        vm.onResume()
        settle()
        assertEquals("one two", vm.editor.text)

        writable("Notes", true)
        vm.onPause()
        settle()
        assertEquals("one two", disk("Notes", "A.md"))
    }

    @Test
    fun aFailedSaveOfOldTextDoesNotComeBackOverNewText() {
        open("Notes", "A.md" to "one")
        vm.openFile("A.md")
        writable("Notes", false)
        type("one two")
        slowDisk {
            vm.flushAll()
            vm.deleteNote("A.md")
        }
        settle()
        writable("Notes", true)
        vm.onPause()
        settle()
        // The note is gone in the app, so its failed save does not make it again.
        assertEquals(emptySet<String>(), vm.files.keys)
    }
}
