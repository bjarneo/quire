package app.quire.notes.state

import app.quire.notes.core.Update
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.SequenceInputStream

/** When the app looks for a newer release, and what it says. */
class UpdateCheckTest : AppTest() {
    private fun release(v: String) =
        """{"tag_name":"v$v","assets":[{"name":"quire-$v-android.apk","browser_download_url":"${Update.DOWNLOADS}v$v/quire-$v-android.apk"}]}"""

    @Test
    fun theAppLooksForAnUpdateTenSecondsAfterTheStartAndEverySixHours() {
        pass(9_999)
        assertEquals(emptyList<String>(), Web.asked)
        Web.answer = { Web.text(release("99.0.0")) }
        pass(1)
        until("the update shows") { vm.showUpdate() }
        assertEquals(listOf(Update.LATEST), Web.asked)
        assertEquals("99.0.0", vm.update!!.version)
        pass(6L * 60 * 60 * 1000)
        until("the next check runs") { Web.asked.size == 2 }
        assertTrue(vm.showUpdate())
    }

    @Test
    fun checkNowSaysWhatItFound() {
        vm.checkNow()
        until("the check without a network ends") { !vm.checking }
        assertEquals("GitHub did not answer. Check the connection and try again.", vm.updateNote)
        Web.answer = { Web.text(release(vm.appVersion)) }
        vm.checkNow()
        until("the check ends") { !vm.checking }
        assertEquals("Quire is up to date.", vm.updateNote)
    }

    @Test
    fun aDownloadThatStopsLeavesNoFile() {
        Web.answer = { url ->
            if (url == Update.LATEST) Web.text(release("99.0.0"))
            // 100 KB of the file, and then the network is gone.
            else SequenceInputStream(ByteArrayInputStream(ByteArray(100_000)), object : InputStream() {
                override fun read(): Int = throw IOException("No network.")
            })
        }
        vm.checkNow()
        until("the update shows") { vm.showUpdate() }
        vm.startUpdate()
        until("the download ends") { !vm.updating }
        assertEquals("Quire could not download the update. Try again later.", vm.notice)
        // Half a file would take the room of the notes on a full disk.
        assertEquals(emptyList<String>(), File(app.cacheDir, "updates").list()!!.toList())
        assertTrue(vm.showUpdate())
    }
}
