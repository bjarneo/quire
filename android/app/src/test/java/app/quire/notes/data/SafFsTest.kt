package app.quire.notes.data

import android.app.Application
import android.content.ContentResolver
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.nio.file.Files
import java.util.concurrent.CountDownLatch
import kotlin.concurrent.thread

/** The notes folder that the person picked, on the storage of a phone. */
class SafFsTest {
    private lateinit var root: File
    private lateinit var phone: Phone
    private lateinit var fs: SafFs

    @Before
    fun start() {
        root = Files.createTempDirectory("quire-saf").toFile()
        File(root, "Notes").mkdirs()
        phone = Phone(root)
        val app = object : Application() {
            override fun getContentResolver() = ContentResolver(phone)
        }
        fs = SafFs(app, phone.tree("Notes"))
    }

    @After
    fun stop() {
        root.deleteRecursively()
    }

    private fun put(path: String, text: String) = File(root, "Notes/$path").also { it.parentFile?.mkdirs() }.writeText(text)
    private fun text(path: String): String? = File(root, "Notes/$path").takeIf { it.isFile }?.readText()
    private fun all(): List<String> = File(root, "Notes").walkTopDown().filter { it.isFile }.map { it.relativeTo(File(root, "Notes")).path }.toList().sorted()

    @Test
    fun aFolderLoadsWithItsNotesAndImages() {
        put("Økt.md", "﻿en\r\nto")
        put("Turer/Oslo.md", "ski")
        put("Turer/kart.png", "png")
        put(".trash/Old.md", "old")
        put("other.txt", "no note")
        val l = fs.load()
        assertEquals(mapOf("Turer/Oslo.md" to "ski", "Økt.md" to "en\nto"), l.files)
        assertEquals(setOf("Turer"), l.folders)
        assertEquals(setOf("Turer/kart.png"), l.images.keys)
        assertTrue(l.trash)
        // The line ends and the byte order mark of the file stay.
        fs.write("Økt.md", "en\nto\ntre")
        assertEquals("﻿en\r\nto\r\ntre", text("Økt.md"))
        assertEquals("/sdcard/Notes", fs.displayPath)
    }

    @Test
    fun aNoteIsMadeWrittenRenamedMovedAndDeleted() {
        assertFalse(fs.load().trash)
        fs.write("Turer/Oslo.md", "lang tekst")
        fs.write("Turer/Oslo.md", "kort")
        assertEquals("kort", text("Turer/Oslo.md"))
        fs.rename("Turer/Oslo.md", "Turer/Bergen.md")
        fs.move("Turer/Bergen.md", "Bergen.md")
        assertEquals("kort", text("Bergen.md"))
        fs.delete("Bergen.md")
        assertEquals(listOf(".trash/Bergen.md"), all())
        fs.write("Bergen.md", "ny")
        fs.delete("Bergen.md")
        assertEquals("ny", text(".trash/Bergen 2.md"))
        fs.mkdirs("A/B")
        fs.write("A/B/C.md", "c")
        fs.deleteDir("A/B")
        assertEquals("c", text(".trash/A - B/C.md"))
    }

    @Test
    fun aPictureLoadsWhileTheFolderIsReadAgain() {
        put("A.md", "a")
        put("kart.png", "png")
        fs.load()
        val reading = CountDownLatch(1)
        val go = CountDownLatch(1)
        phone.onRead = { if (it == "A.md") { reading.countDown(); go.await() } }
        val t = thread { fs.load() }
        reading.await()
        try {
            assertArrayEquals("png".toByteArray(), fs.readBytes("kart.png"))
        } finally {
            go.countDown()
            t.join()
        }
    }

    @Test
    fun aReadThatStopsHalfwayMakesNoSecondNote() {
        put("A.md", "a")
        put("B.md", "b")
        fs.load()
        phone.dead += "A.md"
        assertTrue(runCatching { fs.load() }.isFailure)
        phone.dead.clear()
        fs.write("B.md", "b, saved")
        assertEquals(listOf("A.md", "B.md"), all())
        assertEquals("b, saved", text("B.md"))
    }

    @Test
    fun aNoteThatCantBeReadNeverLooksEmpty() {
        put("A.md", "a")
        phone.dead += "A.md"
        assertEquals("Quire cannot read A.md.", runCatching { fs.load() }.exceptionOrNull()?.message)
        phone.dead.clear()
        assertEquals("a", fs.load().files["A.md"])
    }

    @Test
    fun aNoteThatCantBeReadIsNotDeleted() {
        put("A.md", "a")
        put("Old/B.md", "b")
        fs.load()
        phone.dead += listOf("A.md", "B.md")
        assertTrue(runCatching { fs.delete("A.md") }.isFailure)
        phone.canMove = false
        assertTrue(runCatching { fs.deleteDir("Old") }.isFailure)
        assertEquals("a", text("A.md"))
        assertEquals("b", text("Old/B.md"))
    }

    @Test
    fun theFolderSaysWhichNameANoteGot() {
        fs.load()
        assertEquals("Hva nå_.md", fs.write("Hva nå?.md", "en"))
        assertEquals("en", text("Hva nå_.md"))
        // The next save finds the same file under its real name.
        assertEquals("Hva nå_.md", fs.write("Hva nå_.md", "to"))
        assertEquals("Hva_/Sted_.md", fs.write("Hva?/Sted*.md", "tre"))
        assertEquals("Tid_ 10_30", fs.mkdirs("Tid: 10|30"))
        assertEquals("kart _1_.png", fs.writeBytes("kart <1>.png", byteArrayOf(1)))
        assertEquals(listOf("Hva nå_.md", "Hva_/Sted_.md", "kart _1_.png"), all())
        assertEquals("Når_.md", fs.rename("Hva nå_.md", "Når?.md"))
        assertEquals("to", text("Når_.md"))
        // "Når?" is this name already.
        assertEquals("Når_.md", fs.rename("Når_.md", "Når?.md"))
        fs.delete("Når_.md")
        assertEquals(listOf(".trash/Når_.md", "Hva_/Sted_.md", "kart _1_.png"), all())
    }

    @Test
    fun aNewFileNeverGoesOverAFileOfAnotherApp() {
        fs.load()
        put("Plan.md", "from another app")
        assertEquals("Plan (1).md", fs.write("Plan.md", "mine"))
        assertEquals("from another app", text("Plan.md"))
        assertEquals("mine", text("Plan (1).md"))
    }

    @Test
    fun lettersInAnotherCaseAreTheSameFolder() {
        put("journal/1.md", "1")
        fs.load()
        assertEquals("journal/2.md", fs.write("Journal/2.md", "2"))
        assertEquals("journal", fs.mkdirs("JOURNAL"))
        assertEquals(listOf("journal/1.md", "journal/2.md"), all())
    }

    @Test
    fun aNameCanChangeOnlyItsLetterCase() {
        put("ideas.md", "en")
        fs.load()
        assertEquals("Ideas.md", fs.rename("ideas.md", "Ideas.md"))
        assertEquals(listOf("Ideas.md"), all())
        fs.write("Ideas.md", "to")
        assertEquals("to", text("Ideas.md"))
    }

    @Test
    fun aNoteThatAnotherAppDeletedIsMadeAgainBySavingIt() {
        put("Old/A.md", "a")
        fs.load()
        File(root, "Notes/Old").deleteRecursively()
        assertEquals("Old/A.md", fs.write("Old/A.md", "a, blåbær"))
        assertEquals("a, blåbær", text("Old/A.md"))
        assertEquals(listOf("Old/A.md"), all())
    }

    @Test
    fun aSaveThatTheDiskRefusesMakesNoSecondNote() {
        put("A.md", "a")
        fs.load()
        File(root, "Notes/A.md").setWritable(false)
        assertTrue(runCatching { fs.write("A.md", "b") }.isFailure)
        File(root, "Notes/A.md").setWritable(true)
        fs.write("A.md", "c")
        assertEquals(listOf("A.md"), all())
        assertEquals("c", text("A.md"))
    }

    @Test
    fun aNewNoteOnAFullDiskLeavesNoHalfFile() {
        fs.load()
        phone.room = 3
        assertTrue(runCatching { fs.write("A.md", "a, blåbær") }.isFailure)
        assertEquals(emptyList<String>(), all())
        phone.room = Long.MAX_VALUE
        assertEquals("A.md", fs.write("A.md", "a, blåbær"))
        assertEquals("a, blåbær", text("A.md"))
    }

    @Test
    fun aShorterTextLeavesNothingOfTheOldOne() {
        put("A.md", "a long text")
        phone.canCut = false
        fs.load()
        fs.write("A.md", "a")
        assertEquals("a", text("A.md"))
    }

    @Test
    fun aVeryLongNameKeepsItsExtension() {
        fs.load()
        val real = fs.write("Blåbær ".repeat(40) + "slutt.md", "a")
        assertTrue(real, real.endsWith(" slutt.md") && real.toByteArray().size <= 255)
        fs.write(real, "b")
        assertEquals(listOf(real), all())
        assertEquals("b", text(real))
    }

    @Test
    fun aProviderWithoutAMoveKeepsEveryFile() {
        put("Old/A.md", "a")
        put("Old/Sub/kart.png", "png")
        put("B.md", "b")
        phone.canMove = false
        fs.load()
        assertEquals("Ny/B.md", fs.move("B.md", "Ny/B.md"))
        fs.deleteDir("Old")
        assertEquals(listOf(".trash/Old/A.md", ".trash/Old/Sub/kart.png", "Ny/B.md"), all())
        assertEquals("png", text(".trash/Old/Sub/kart.png"))
    }

    @Test
    fun aMoveNeverGoesOverAnotherNote() {
        put("plan.md", "root")
        put("Work/Plan.md", "work")
        fs.load()
        assertEquals("plan.md is already in Work.", runCatching { fs.move("plan.md", "Work/plan.md") }.exceptionOrNull()?.message)
        assertEquals("root", text("plan.md"))
        assertEquals("work", text("Work/Plan.md"))
    }
}
