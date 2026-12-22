package app.quire.notes.state

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** A new name or a new folder for a note, and the links to it. */
class RenameTest : AppTest() {
    private fun rename(path: String, name: String) {
        vm.openFile(path)
        vm.startRename()
        vm.renameVal = vm.renameVal.copy(name)
        vm.commitRename()
    }

    @Test
    fun linksToOtherNotesWithTheSameNameStay() {
        open(
            "Notes", "Archive/Plan.md" to "old plan", "Work/Plan.md" to "work plan",
            "Index.md" to "[[Plan]], [[Work/Plan]], [[work/plan|the work]], [[Archive/Plan]]",
        )
        // [[Plan]] opens Archive/Plan. The new name of Work/Plan has nothing to do with it.
        rename("Work/Plan.md", "Budsjett på ny")
        settle()
        assertEquals("[[Plan]], [[Work/Budsjett på ny]], [[Work/Budsjett på ny|the work]], [[Archive/Plan]]", vm.files["Index.md"])
        assertEquals(vm.files["Index.md"], disk("Notes", "Index.md"))
        assertEquals("work plan", disk("Notes", "Work/Budsjett på ny.md"))
        assertEquals("Work/Budsjett på ny.md", vm.active)
    }

    @Test
    fun everyLinkToTheRenamedNoteFollows() {
        open(
            "Notes", "Work/Plan.md" to "see [[Plan]]",
            "Index.md" to "[[plan]] [[ Plan |alias]] [[Work/Plan]] ![[Plan]] [[Plans]]",
        )
        rename("Work/Plan.md", "Kjøp 100 \$1 (nå)")
        settle()
        assertEquals("[[Kjøp 100 \$1 (nå)]] [[Kjøp 100 \$1 (nå)|alias]] [[Work/Kjøp 100 \$1 (nå)]] ![[Kjøp 100 \$1 (nå)]] [[Plans]]", vm.files["Index.md"])
        assertEquals("see [[Kjøp 100 \$1 (nå)]]", vm.editor.text)
        assertEquals("see [[Kjøp 100 \$1 (nå)]]", disk("Notes", "Work/Kjøp 100 \$1 (nå).md"))
        assertEquals(null, disk("Notes", "Work/Plan.md"))
    }

    @Test
    fun aLinkByNameBecomesAPathWhenTheNameLeadsToAnotherNote() {
        open("Notes", "Archive/Plan.md" to "old plan", "Work/Idea.md" to "", "Index.md" to "[[Idea]]")
        rename("Work/Idea.md", "Plan")
        settle()
        assertEquals("[[Work/Plan]]", vm.files["Index.md"])
        // The same when a move puts another note with that name first.
        vm.moveNote("Work/Plan.md", "")
        settle()
        assertEquals("[[Plan]]", vm.files["Index.md"])
    }

    @Test
    fun aMovedNoteKeepsItsLinks() {
        open("Notes", "Drafts/Idea.md" to "drafts", "Idea.md" to "root", "Index.md" to "[[Idea]] [[Drafts/Idea]] [[idea|x]]")
        vm.moveNote("Idea.md", "Zoo")
        settle()
        assertEquals(setOf("Drafts/Idea.md", "Zoo/Idea.md", "Index.md"), vm.files.keys)
        // [[Idea]] would open Drafts/Idea now.
        assertEquals("[[Zoo/Idea]] [[Drafts/Idea]] [[Zoo/Idea|x]]", vm.files["Index.md"])
        assertEquals("root", disk("Notes", "Zoo/Idea.md"))
    }

    @Test
    fun aMoveLeavesALinkByNameAsItIs() {
        open("Notes", "Drafts/Idea.md" to "", "Index.md" to "[[idea]] [[drafts/idea]]")
        vm.moveNote("Drafts/Idea.md", "Done")
        settle()
        assertEquals("[[idea]] [[Done/Idea]]", vm.files["Index.md"])
    }

    @Test
    fun aMovedNoteKeepsItsImages() {
        val text = "![a](../attachments/x%201.png \"T\") ![b](<own bær.png>)\n![c](attachments/x%201.png) ![d](../gone.png) " +
            "![[x 1.png]] ![e](https://x.no/a.png)\n\n```\n![f](own.png)\n```\n"
        open("Notes", "Drafts/Plan.md" to text, "attachments/x 1.png" to "x", "Drafts/own bær.png" to "x", "Drafts/own.png" to "x")
        vm.moveNote("Drafts/Plan.md", "")
        settle()
        val moved = text.replace("../attachments/x%201.png", "attachments/x%201.png").replace("<own bær.png>", "Drafts/own%20bær.png")
        assertEquals(moved, vm.files["Plan.md"])
        // From the root it moves on with no change: the paths from the folder root still work.
        vm.moveNote("Plan.md", "Mål/2026")
        settle()
        assertEquals(moved, disk("Notes", "Mål/2026/Plan.md"))
    }

    @Test
    fun anUnlockedNoteKeepsItsImagesToo() {
        open("Notes", "Privat/Dagbok.md" to sealed("![a](a.png)"), "Privat/a.png" to "x")
        unlock("Privat/Dagbok.md")
        vm.moveNote("Privat/Dagbok.md", "")
        settle()
        assertEquals("![a](Privat/a.png)", vm.editor.text)
        vm.relock()
        unlock("Dagbok.md")
        assertEquals("![a](Privat/a.png)", vm.editor.text)
    }

    @Test
    fun aTakenNameSaysSoAndChangesNothing() {
        open("Notes", "Work/Ideas.md" to "ideas", "Work/Plan.md" to "plan")
        // A phone folder does not tell "ideas" from "Ideas".
        rename("Work/Plan.md", "ideas")
        settle()
        assertFalse(vm.renaming)
        assertEquals("A note named ideas is already in Work/.", vm.notice)
        assertEquals("plan", disk("Notes", "Work/Plan.md"))
        assertEquals("ideas", disk("Notes", "Work/Ideas.md"))
        assertEquals("Work/Plan.md", vm.active)
    }

    @Test
    fun theLettersOfANameCanChangeTheirCase() {
        open("Notes", "ideas.md" to "one", "Index.md" to "[[ideas]]")
        rename("ideas.md", "Ideas")
        settle()
        assertEquals("one", disk("Notes", "Ideas.md"))
        assertEquals("[[Ideas]]", vm.files["Index.md"])
    }

    @Test
    fun aNameThatStartsWithADotIsRefused() {
        open("Notes", "Plan.md" to "plan")
        rename("Plan.md", ".plan")
        settle()
        assertEquals("Quire hides notes that start with a dot. Pick another name.", vm.notice)
        assertEquals("plan", disk("Notes", "Plan.md"))
        assertEquals("Plan.md", vm.active)
    }

    @Test
    fun aTypedNameCanEndInMdAndCannotBeTooLong() {
        open("Notes", "Plan.md" to "plan")
        rename("Plan.md", "Tur.md")
        settle()
        assertEquals("plan", disk("Notes", "Tur.md"))
        rename("Tur.md", "å".repeat(127))
        settle()
        assertEquals("This name is too long. Pick a shorter name.", vm.notice)
        assertEquals("Tur.md", vm.active)
    }

    @Test
    fun aRenameSavesTheLastWordsFirst() {
        open("Notes", "Plan.md" to "plan")
        vm.openFile("Plan.md")
        type("plan, blåbær")
        rename("Plan.md", "Tur")
        settle()
        assertEquals("plan, blåbær", disk("Notes", "Tur.md"))
        assertEquals(null, disk("Notes", "Plan.md"))
    }

    @Test
    fun aRenameThatFailsChangesNothingAndKeepsTheText() {
        open("Notes", "Plan.md" to "plan", "Index.md" to "[[Plan]]")
        vm.openFile("Plan.md")
        type("plan, blåbær")
        // Another app put a folder with this name there.
        File(dir, "Notes/Tur.md/x").mkdirs()
        rename("Plan.md", "Tur")
        settle()
        assertTrue(vm.notice, vm.notice!!.startsWith("Could not rename Plan."))
        assertEquals("Plan.md", vm.active)
        assertEquals(setOf("Plan.md", "Index.md"), vm.files.keys)
        assertEquals("plan, blåbær", vm.editor.text)
        assertEquals("plan, blåbær", disk("Notes", "Plan.md"))
        assertEquals("[[Plan]]", disk("Notes", "Index.md"))
    }

    @Test
    fun theNameFieldBelongsToTheNoteItOpenedOn() {
        open("Notes", "A.md" to "a", "B.md" to "b")
        vm.onResume()
        vm.openFile("B.md")
        vm.openFile("A.md")
        vm.startRename()
        vm.renameVal = vm.renameVal.copy("Turen til Bodø")
        // Another app deletes the note, and the tab of B takes its place.
        File(dir, "Notes/A.md").delete()
        vm.onResume()
        settle()
        assertEquals("B.md", vm.active)
        vm.commitRename()
        settle()
        assertEquals("b", disk("Notes", "B.md"))
        assertEquals(setOf("B.md"), vm.files.keys)
        assertFalse(vm.renaming)
    }

    @Test
    fun anUnlockedNoteStaysUnlockedUnderItsNewName() {
        open("Notes", "Diary.md" to sealed("the secret"), "Index.md" to "[[Diary]]")
        unlock("Diary.md")
        type("the new secret")
        rename("Diary.md", "Dagbok")
        settle()
        assertEquals("the new secret", vm.editor.text)
        assertEquals("[[Dagbok]]", vm.files["Index.md"])
        vm.relock()
        unlock("Dagbok.md")
        assertEquals("the new secret", vm.editor.text)
        // A move keeps it too.
        vm.moveNote("Dagbok.md", "Privat")
        settle()
        assertEquals("the new secret", vm.editor.text)
        assertEquals("Privat/Dagbok.md", vm.active)
    }

    @Test
    fun aLockedNoteShowsNothingAfterARenameOrAMove() {
        open("Notes", "Diary.md" to sealed("the secret"))
        rename("Diary.md", "Dagbok")
        settle()
        assertEquals("", vm.editor.text)
        vm.moveNote("Dagbok.md", "Privat")
        settle()
        assertEquals("", vm.editor.text)
        assertTrue(vm.noteLocked("Privat/Dagbok.md"))
    }

    @Test
    fun wordsTypedDuringARenameGoToTheNewName() {
        open("Notes", "Plan.md" to "plan")
        slowDisk {
            rename("Plan.md", "Tur")
            type("plan, blåbær")
            // The app leaves the screen before the disk is done.
            vm.onPause()
        }
        settle()
        assertEquals("Tur.md", vm.active)
        assertEquals("plan, blåbær", vm.editor.text)
        assertEquals("plan, blåbær", disk("Notes", "Tur.md"))
        assertEquals(null, disk("Notes", "Plan.md"))
    }

    @Test
    fun aNoteThatMovesTakesNoOtherChangeOfItsPlace() {
        open("Notes", "Work/Plan.md" to "plan", "B.md" to "b")
        slowDisk {
            vm.moveNote("Work/Plan.md", "Done")
            rename("Work/Plan.md", "Tur")
            assertEquals("Quire is still moving Plan. Try again in a moment.", vm.notice)
            vm.deleteNote("Work/Plan.md")
            vm.moveNote("Work/Plan.md", "")
            vm.deleteFolder("Work")
        }
        settle()
        assertEquals(setOf("Done/Plan.md", "B.md"), vm.files.keys)
        assertEquals("plan", disk("Notes", "Done/Plan.md"))
        assertEquals(emptyList<String>(), trash("Notes"))
        assertEquals("Done/Plan.md", vm.active)
    }

    @Test
    fun aRenameNeverGoesOverAFileThatQuireDoesNotKnow() {
        open("Notes", "Plan.md" to "plan")
        File(dir, "Notes/Tur.md").writeText("from another app")
        rename("Plan.md", "Tur")
        settle()
        assertEquals("from another app", disk("Notes", "Tur.md"))
        assertEquals("plan", disk("Notes", "Plan.md"))
        assertEquals("Plan.md", vm.active)
    }
}
