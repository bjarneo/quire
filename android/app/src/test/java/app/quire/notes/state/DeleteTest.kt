package app.quire.notes.state

import app.quire.notes.core.Lock
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** A delete moves the last text of a note to .trash. */
class DeleteTest : AppTest() {
    @Test
    fun theTrashHoldsTheWordsTypedJustBeforeTheDelete() {
        open("Notes", "A.md" to "one", "B.md" to "b")
        vm.openFile("A.md")
        type("one two")
        vm.deleteNote()
        settle()
        assertEquals(null, disk("Notes", "A.md"))
        assertEquals("one two", disk("Notes", ".trash/A.md"))
        assertEquals(setOf("B.md"), vm.files.keys)
        // A late save does not bring the note back.
        pass(1000)
        assertEquals(null, disk("Notes", "A.md"))
    }

    @Test
    fun twoQuickDeletesTakeOneNoteEach() {
        open("Notes", "A.md" to "a", "B.md" to "b", "C.md" to "c")
        listOf("A.md", "B.md", "C.md").forEach { vm.openFile(it) }
        vm.openFile("A.md")
        slowDisk {
            vm.deleteNote("A.md")
            vm.deleteNote("A.md")
        }
        settle()
        assertEquals(setOf("B.md", "C.md"), vm.files.keys)
        assertEquals("B.md", vm.active)
        assertEquals(listOf("A.md"), trash("Notes"))
    }

    @Test
    fun aNoteWithANewPasswordGoesToTheTrashSealed() {
        open("Notes", "A.md" to sealed("the secret"))
        unlock("A.md")
        type("the new secret")
        vm.deleteNote()
        settle()
        val t = disk("Notes", ".trash/A.md")!!
        assertEquals("the new secret", Lock.open(t, PASSWORD).text)
        assertTrue(vm.unlocked.isEmpty())
        assertTrue(File(dir, "Notes/.trash").isDirectory)
    }
}
