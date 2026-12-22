package app.quire.notes.state

import app.quire.notes.core.Lock
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** What stays behind when another notes folder opens. */
class VaultSwitchTest : AppTest() {
    @Test
    fun anUnlockedNoteLocksAgainWhenAnotherFolderOpens() {
        open("Private", "Diary.md" to sealed("the secret"))
        unlock("Diary.md")
        assertEquals("the secret", vm.activeText())

        open("Work", "Diary.md" to "# Work diary")
        vm.openFile("Diary.md")
        assertTrue(vm.unlocked.isEmpty())
        assertEquals("# Work diary", vm.editor.text)

        type("# Work diary\n\nMonday")
        pass(500)
        assertEquals("# Work diary\n\nMonday", disk("Work", "Diary.md"))
        assertTrue(Lock.isLocked(disk("Private", "Diary.md")!!))
    }

    @Test
    fun anUnlockThatEndsDuringTheSwitchStaysInTheOldFolder() {
        open("Private", "Diary.md" to sealed("the secret", rounds = 100_000))
        val work = folder("Work", "Diary.md" to "# Work diary")
        vm.openFile("Diary.md")
        vm.unlock(PASSWORD)
        // The key is ready, and its answer waits for the main thread when the other folder opens.
        while (vm.lockBusy && !MainQueue.due()) Thread.sleep(1)
        vm.openVault(work)
        settle()
        assertEquals("Work", vm.vault!!.name)
        assertTrue(vm.unlocked.isEmpty())
        assertEquals("# Work diary", vm.textOf("Diary.md"))
    }

    @Test
    fun theWelcomeScreenLocksTheNotes() {
        val ref = open("Private", "Diary.md" to sealed("the secret"))
        unlock("Diary.md")
        type("the new secret")
        vm.goWelcome()
        assertTrue(vm.unlocked.isEmpty())
        settle()

        vm.openVault(ref)
        settle()
        vm.openFile("Diary.md")
        assertTrue(vm.noteLocked("Diary.md"))
        assertEquals("", vm.editor.text)
        // The text from before the switch is on disk.
        unlock("Diary.md")
        assertEquals("the new secret", vm.activeText())
        assertFalse(vm.noteLocked("Diary.md"))
    }

    @Test
    fun aDoubleTapOnAFolderKeepsTheWordsTypedAfterIt() {
        val ref = folder("Notes", "A.md" to "one")
        slowDisk {
            vm.openVault(ref)
            vm.openVault(ref)
        }
        while (vm.screen != Screen.Vault) MainQueue.step()
        vm.openFile("A.md")
        type("one two")
        pass(500)
        assertEquals("one two", vm.editor.text)
        assertEquals("one two", disk("Notes", "A.md"))
    }

    @Test
    fun theLastTappedFolderOpens() {
        val a = folder("First", "A.md" to "a")
        val b = folder("Second", "B.md" to "b")
        slowDisk {
            vm.openVault(a)
            vm.openVault(b)
        }
        while (vm.screen != Screen.Vault) MainQueue.step()
        assertEquals("Second", vm.vault!!.name)
        settle()
        assertEquals("Second", vm.vault!!.name)
        assertEquals(setOf("B.md"), vm.files.keys)
        assertEquals(null, vm.notice)
    }

    @Test
    fun wordsTypedWhileANoteMovesAreSavedWhenAnotherFolderOpens() {
        open("Notes", "A.md" to "one")
        val work = folder("Work", "B.md" to "b")
        vm.openFile("A.md")
        slowDisk {
            vm.moveNote("A.md", "Old")
            type("one two")
            vm.goWelcome()
            vm.openVault(work)
        }
        settle()
        assertEquals("Work", vm.vault!!.name)
        assertEquals("one two", disk("Notes", "Old/A.md"))
        assertEquals(null, disk("Notes", "A.md"))
    }

    @Test
    fun wordsTypedWhileAnotherFolderLoadsGoToTheFolderTheyBelongTo() {
        open("Notes", "A.md" to "one")
        val work = folder("Work", "A.md" to "work")
        vm.openFile("A.md")
        slowDisk {
            vm.openVault(work)
            type("one two")
        }
        pass(500)
        assertEquals("one two", disk("Notes", "A.md"))
        assertEquals("work", disk("Work", "A.md"))
    }

    @Test
    fun twoTapsOnCreateMakeOneFolder() {
        vm.creating = "Diary"
        vm.createVault()
        vm.createVault()
        settle()
        assertEquals(listOf("Diary"), File(dir, "files/vaults").list()!!.toList())
        assertEquals(listOf("Diary"), vm.vaults.map { it.name })
        assertEquals("Diary", vm.vault!!.name)
        // An empty name still makes a folder.
        vm.creating = " "
        vm.createVault()
        settle()
        assertEquals("Untitled notebook", vm.vault!!.name)
    }

    @Test
    fun aFolderInTheStorageOfTheAppIsAlwaysInTheList() {
        folder("files/vaults/Diary", "2026/May.md" to "a", "June.md" to "b", ".trash/Old.md" to "c")
        folder("files/vaults/Empty")
        startApp()
        assertEquals(listOf("Diary" to 2), vm.vaults.map { it.name to it.count })
        assertTrue(vm.onlyInList(vm.vaults[0]))

        // The next start finds the same folder in the list and adds nothing.
        startApp()
        assertEquals(1, vm.vaults.size)
        vm.openVault(vm.vaults[0])
        settle()
        assertEquals(setOf("2026/May.md", "June.md"), vm.files.keys)
    }
}
