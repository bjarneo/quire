package app.quire.notes.state

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The read of the folder when the app comes back to the front. */
class RefreshTest : AppTest() {
    private fun openInFront(vararg notes: Pair<String, String>) {
        open("Notes", *notes)
        // The first resume belongs to the start.
        vm.onResume()
    }

    private fun other(path: String, text: String?) {
        val f = File(dir, "Notes/$path")
        if (text == null) f.delete() else f.also { it.parentFile?.mkdirs() }.writeText(text)
    }

    /** The app comes back, and [act] happens while it still reads the folder. */
    private fun comeBack(act: () -> Unit = {}) {
        slowDisk {
            vm.onResume()
            act()
        }
        settle()
    }

    @Test
    fun changesOfOtherAppsShow() {
        openInFront("A.md" to "one", "B.md" to "b")
        vm.openFile("A.md")
        other("A.md", "one, from another app")
        other("B.md", null)
        other("Nytt/Blåbær.md", "new")
        comeBack()
        assertEquals("one, from another app", vm.editor.text)
        assertEquals(setOf("A.md", "Nytt/Blåbær.md"), vm.files.keys)
        assertEquals(setOf("Nytt"), vm.folders)
    }

    @Test
    fun aNoteMadeDuringTheReadStaysOpen() {
        openInFront("A.md" to "one")
        vm.openFile("A.md")
        comeBack { vm.newNote("Blåbær") }
        assertEquals("Blåbær.md", vm.active)
        assertEquals("# Blåbær\n\n", vm.editor.text)
        assertEquals(setOf("A.md", "Blåbær.md"), vm.files.keys)
        assertEquals("# Blåbær\n\n", disk("Notes", "Blåbær.md"))
    }

    @Test
    fun aNoteDeletedDuringTheReadStaysAway() {
        openInFront("A.md" to "one", "B.md" to "b")
        other("B.md", "b, from another app")
        comeBack { vm.deleteNote("A.md") }
        assertEquals(mapOf("B.md" to "b, from another app"), vm.files)
    }

    @Test
    fun aNoteRenamedDuringTheReadKeepsItsNewName() {
        openInFront("A.md" to "one")
        vm.openFile("A.md")
        comeBack {
            vm.startRename()
            vm.renameVal = vm.renameVal.copy("Tur")
            vm.commitRename()
        }
        assertEquals("Tur.md", vm.active)
        assertEquals("one", vm.editor.text)
        assertEquals(mapOf("Tur.md" to "one"), vm.files)
        assertEquals("one", disk("Notes", "Tur.md"))
    }

    @Test
    fun aFolderMadeDuringTheReadStays() {
        openInFront("A.md" to "one")
        comeBack {
            vm.startNewFolder("")
            vm.newFolderName = vm.newFolderName.copy("Turer")
            vm.commitNewFolder()
        }
        assertEquals(setOf("Turer"), vm.folders)
        assertTrue(File(dir, "Notes/Turer").isDirectory)
    }

    @Test
    fun wordsTypedDuringTheReadWinOverTheTextOnDisk() {
        openInFront("A.md" to "one")
        vm.openFile("A.md")
        other("A.md", "one, from another app")
        comeBack { type("one two") }
        assertEquals("one two", vm.editor.text)
        pass(500)
        assertEquals("one two", disk("Notes", "A.md"))
    }

    @Test
    fun theOpenNoteThatIsGoneClosesItsTab() {
        openInFront("A.md" to "one", "B.md" to "b")
        vm.openFile("B.md")
        vm.openFile("A.md")
        other("A.md", null)
        comeBack()
        assertEquals("B.md", vm.active)
        assertEquals("b", vm.editor.text)
        assertEquals(listOf("B.md"), vm.tabs)
    }

    @Test
    fun aFolderThatIsGoneKeepsTheTextInTheEditor() {
        openInFront("A.md" to "one")
        vm.openFile("A.md")
        File(dir, "Notes").deleteRecursively()
        comeBack()
        assertEquals("A.md", vm.active)
        assertEquals("one", vm.editor.text)
    }

    @Test
    fun anUnlockedNoteThatAnotherAppDeletedLeavesNoSecret() {
        openInFront("Diary.md" to sealed("the secret"))
        unlock("Diary.md")
        other("Diary.md", null)
        comeBack()
        assertEquals(null, vm.active)
        assertTrue(vm.unlocked.isEmpty())
        vm.newNote("Diary")
        assertEquals("# Diary\n\n", vm.editor.text)
        type("# Diary\n\nMonday")
        pass(500)
        assertEquals("# Diary\n\nMonday", disk("Notes", "Diary.md"))
    }

    @Test
    fun anUnlockedNoteShowsTheTextThatAnotherDeviceSealed() {
        openInFront("Diary.md" to sealed("the secret"))
        unlock("Diary.md")
        other("Diary.md", sealed("the secret, and more"))
        comeBack()
        assertEquals("the secret, and more", vm.editor.text)
        // Without its password it is a plain note.
        other("Diary.md", "no secret")
        comeBack()
        assertEquals("no secret", vm.editor.text)
        assertTrue(vm.unlocked.isEmpty())
    }
}
