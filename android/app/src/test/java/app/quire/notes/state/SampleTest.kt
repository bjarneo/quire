package app.quire.notes.state

import app.quire.notes.core.Sample
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File

/** The sample folder "Field Notes": the first start, and Restore in the settings. */
class SampleTest : AppTest() {
    private val notes = "files/vaults/Field Notes"

    @Before
    fun firstStart() {
        app.prefs("quire").clear()
        startApp()
    }

    @Test
    fun theFirstStartOpensTheSampleNotes() {
        assertEquals("Field Notes", vm.vault!!.name)
        assertEquals(Sample.files, vm.files)
        assertEquals(Sample.tabs, vm.tabs)
        assertEquals(Sample.files["Welcome.md"], disk(notes, "Welcome.md"))
    }

    @Test
    fun restoreKeepsTheNotesOfThePerson() {
        vm.newNoteAtPath("Trips/Oslo på ski")
        type("# Oslo på ski\n\nHusk smøring")
        vm.openFile("Ideas.md")
        type("# Ideas\n\nMy own idea")
        vm.resetSample()
        settle()

        assertEquals("# Oslo på ski\n\nHusk smøring", vm.files["Trips/Oslo på ski.md"])
        assertEquals("# Oslo på ski\n\nHusk smøring", disk(notes, "Trips/Oslo på ski.md"))
        // The sample note is back, and the text it had is in the trash.
        assertEquals(Sample.files["Ideas.md"], vm.files["Ideas.md"])
        assertEquals(listOf("Ideas.md"), trash(notes))
        assertEquals("# Ideas\n\nMy own idea", disk(notes, ".trash/Ideas.md"))
        assertEquals(Sample.tabs, vm.tabs)
        assertEquals(Sample.files.size + 1, vm.vault!!.count)
    }

    @Test
    fun restoreBringsBackASampleFolderThatIsGone() {
        File(dir, notes).deleteRecursively()
        vm.resetSample()
        settle()
        assertEquals(Sample.files, vm.files)
        assertEquals(emptyList<String>(), trash(notes))
    }

    @Test
    fun aRestoreThatFailsSaysSo() {
        File(dir, "$notes/Welcome.md").setWritable(false)
        vm.resetSample()
        settle()
        assertTrue(vm.notice, vm.notice!!.startsWith("Could not restore the sample notes."))
        assertEquals("Field Notes", vm.vault!!.name)
    }

    @Test
    fun aFirstStartWithoutRoomForTheSampleNotesShowsTheWelcomeScreen() {
        app.prefs("quire").clear()
        File(dir, "files/vaults").deleteRecursively()
        File(dir, "files/vaults").writeText("in the way")
        startApp()
        assertEquals(Screen.Welcome, vm.screen)
        assertTrue(vm.notice, vm.notice!!.startsWith("Could not write the sample notes."))
        // The next start tries again.
        File(dir, "files/vaults").delete()
        startApp()
        assertEquals(Sample.files, vm.files)
    }
}
