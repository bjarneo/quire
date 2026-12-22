package app.quire.notes.state

import android.net.Uri
import app.quire.notes.core.ImageSource
import app.quire.notes.core.Lock
import app.quire.notes.data.Phone
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Pictures that go into a note, also when the note changes while they copy. */
class InsertImageTest : AppTest() {
    private fun photo(name: String?, text: String = "png"): Uri = Uri.parse("content://photos/${app.phone.shared.size}").also {
        app.phone.shared[it] = Phone.Shared(name, "image/png", text.toByteArray())
    }

    private fun insert(vararg uris: Uri) {
        vm.insertImages(uris.toList())
        settle()
    }

    @Test
    fun aPictureGoesToAttachmentsAndToTheCaret() {
        pick("Notes", "Turer/Oslo.md" to "ski")
        vm.openFile("Turer/Oslo.md", OpenSel(3, 3))
        insert(photo("kart.png"), photo("på fjellet.png"))
        val text = "ski\n![kart](../attachments/kart.png)\n![på fjellet](../attachments/på%20fjellet.png)\n"
        assertEquals(text, vm.editor.text)
        pass(500)
        assertEquals(text, disk("sdcard/Notes", "Turer/Oslo.md"))
        assertEquals("png", disk("sdcard/Notes", "attachments/kart.png"))
        assertEquals(setOf("attachments/kart.png", "attachments/på fjellet.png"), vm.images.keys)
    }

    @Test
    fun aPictureForAnUnlockedNoteInAnotherTabKeepsTheTextOfTheNote() {
        open("Notes", "Diary.md" to sealed("the secret"), "Plan.md" to "plan")
        unlock("Diary.md")
        slowDisk {
            vm.insertImages(listOf(photo("kart.png")))
            vm.openFile("Plan.md")
        }
        settle()
        assertEquals("the secret\n![kart](attachments/kart.png)\n", vm.textOf("Diary.md"))
        assertEquals("plan", vm.editor.text)
        pass(500)
        assertEquals("the secret\n![kart](attachments/kart.png)\n", Lock.open(disk("Notes", "Diary.md")!!, PASSWORD).text)
    }

    @Test
    fun aPictureForANoteThatLockedMeanwhileSaysSo() {
        val secret = sealed("the secret")
        open("Notes", "Diary.md" to secret, "Plan.md" to "plan")
        for (away in listOf(false, true)) {
            unlock("Diary.md")
            slowDisk {
                vm.insertImages(listOf(photo("kart.png")))
                vm.relock()
                if (away) vm.openFile("Plan.md")
            }
            settle()
            assertEquals("Diary is locked now, so Quire did not add the image to it. The file is in attachments.", vm.notice)
            assertEquals(if (away) "plan" else "", vm.editor.text)
            vm.notice = null
        }
        pass(500)
        assertEquals("the secret", Lock.open(disk("Notes", "Diary.md")!!, PASSWORD).text)
        assertEquals("plan", disk("Notes", "Plan.md"))
    }

    @Test
    fun aPictureForANoteThatMovesWaits() {
        open("Notes", "A.md" to "a")
        vm.openFile("A.md")
        slowDisk {
            vm.moveNote("A.md", "Work")
            vm.insertImages(listOf(photo("kart.png")))
        }
        settle()
        assertEquals("Quire is still moving A. Try again in a moment.", vm.notice)
        assertFalse(File(dir, "Notes/attachments").exists())
        assertEquals("Work/A.md", vm.active)
    }

    @Test
    fun aPictureNeverGoesOverAnotherOne() {
        pick("Notes", "A.md" to "", "Attachments/Kart.png" to "old", "Attachments/Tur_.png" to "old")
        vm.openFile("A.md")
        insert(photo("kart.png", "new"))
        assertEquals("![kart 2](Attachments/kart%202.png)\n", vm.editor.text)
        assertEquals("new", disk("sdcard/Notes", "Attachments/kart 2.png"))
        assertEquals("old", disk("sdcard/Notes", "Attachments/Kart.png"))
        // The phone gives "Tur?" the name "Tur_", and that name is taken.
        insert(photo("Tur?.png", "newer"))
        assertTrue(vm.editor.text, vm.editor.text.endsWith("\n![Tur_ (1)](Attachments/Tur_%20%281%29.png)\n"))
        assertEquals("newer", disk("sdcard/Notes", "Attachments/Tur_ (1).png"))
        assertEquals("newer", String(vm.imageBytes(ImageSource.Vault("Attachments/Tur_ (1).png"))))
        assertEquals(listOf("A.md", "Attachments/Kart.png", "Attachments/Tur_ (1).png", "Attachments/Tur_.png", "Attachments/kart 2.png"), all("sdcard/Notes"))
    }

    @Test
    fun aFileThatIsNoPictureStaysOut() {
        open("Notes", "A.md" to "a")
        vm.openFile("A.md")
        val u = Uri.parse("content://files/1")
        app.phone.shared[u] = Phone.Shared("list.txt", "text/plain", "x".toByteArray())
        insert(u)
        assertTrue(vm.notice!!, vm.notice!!.startsWith("Only images can go into a note"))
        assertEquals("a", vm.editor.text)
        vm.notice = null
        // The source of a picture can stop. The other picture still goes in.
        insert(Uri.parse("content://photos/gone"), photo("kart.png"))
        assertEquals("![kart](attachments/kart.png)\na", vm.editor.text)
        assertNull(vm.images["attachments/gone.png"])
    }
}
