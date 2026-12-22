package app.quire.notes.state

import android.app.Application
import android.content.ContentResolver
import android.content.SharedPreferences
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import app.quire.notes.core.Lock
import app.quire.notes.data.Phone
import app.quire.notes.data.VaultKind
import app.quire.notes.data.VaultRef
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.rules.Timeout
import java.io.File
import java.nio.file.Files
import java.util.Collections
import java.util.concurrent.CountDownLatch

/** Preferences in memory. */
class MemPrefs : SharedPreferences, SharedPreferences.Editor {
    val map = HashMap<String, Any?>()
    override fun getAll(): Map<String, *> = map
    override fun getString(key: String, def: String?): String? = map[key] as String? ?: def
    override fun getStringSet(key: String, def: Set<String>?): Set<String>? = def
    override fun getInt(key: String, def: Int): Int = map[key] as Int? ?: def
    override fun getLong(key: String, def: Long): Long = map[key] as Long? ?: def
    override fun getFloat(key: String, def: Float): Float = map[key] as Float? ?: def
    override fun getBoolean(key: String, def: Boolean): Boolean = map[key] as Boolean? ?: def
    override fun contains(key: String): Boolean = key in map
    override fun edit(): SharedPreferences.Editor = this
    override fun registerOnSharedPreferenceChangeListener(l: SharedPreferences.OnSharedPreferenceChangeListener?) = Unit
    override fun unregisterOnSharedPreferenceChangeListener(l: SharedPreferences.OnSharedPreferenceChangeListener?) = Unit
    override fun putString(key: String, v: String?) = also { map[key] = v }
    override fun putStringSet(key: String, v: Set<String>?) = also { map[key] = v }
    override fun putInt(key: String, v: Int) = also { map[key] = v }
    override fun putLong(key: String, v: Long) = also { map[key] = v }
    override fun putFloat(key: String, v: Float) = also { map[key] = v }
    override fun putBoolean(key: String, v: Boolean) = also { map[key] = v }
    override fun remove(key: String) = also { map.remove(key) }
    override fun clear() = also { map.clear() }
    override fun commit(): Boolean = true
    override fun apply() = Unit
}

/** An app with its preferences in memory and its folders in [dir]. The storage of its [phone] is the folder "sdcard". */
class TestApp(private val dir: File) : Application() {
    private val prefs = HashMap<String, MemPrefs>()
    val phone = Phone(File(dir, "sdcard").also { it.mkdirs() })
    override fun getContentResolver() = ContentResolver(phone)
    fun prefs(name: String) = prefs.getOrPut(name) { MemPrefs() }
    override fun getSharedPreferences(name: String, mode: Int): SharedPreferences = prefs(name)
    override fun getFilesDir() = File(dir, "files").also { it.mkdirs() }
    override fun getCacheDir() = File(dir, "cache").also { it.mkdirs() }
    override fun getNoBackupFilesDir() = File(dir, "no_backup").also { it.mkdirs() }
    override fun getPackageName() = "app.quire.notes"
}

/**
 * Runs the real view model on real folders in a scratch folder. The main thread is [MainQueue].
 * [settle] ends all disk work and what follows from it, and [pass] moves the clock.
 */
abstract class AppTest {
    /** A test that waits for something that never comes fails. */
    @get:Rule
    val limit: Timeout = Timeout.seconds(30)

    protected lateinit var dir: File
    protected lateinit var app: TestApp
    protected lateinit var vm: QuireViewModel
    private val crashes = Collections.synchronizedList(ArrayList<Throwable>())

    @Before
    fun start() {
        MainQueue.reset()
        Web.reset()
        Thread.setDefaultUncaughtExceptionHandler { _, e -> crashes.add(e) }
        dir = Files.createTempDirectory("quire-app").toFile()
        app = TestApp(dir)
        // The sample notes stay out, so each test sees only its own folders.
        app.prefs("quire").putBoolean("sampleCreated", true)
        startApp()
    }

    @After
    fun stop() {
        settle()
        Thread.setDefaultUncaughtExceptionHandler(null)
        dir.walkTopDown().forEach { it.setWritable(true) }
        dir.deleteRecursively()
        crashes.firstOrNull()?.let { throw AssertionError("The app stopped with an error", it) }
    }

    /** Starts the app with the preferences and the folders that are there, as after a stop. */
    protected fun startApp() {
        vm = QuireViewModel(app)
        settle()
    }

    /** A notes folder in the storage of the app, with [notes] as path to text. */
    protected fun folder(name: String, vararg notes: Pair<String, String>): VaultRef {
        val root = File(dir, name).also { it.mkdirs() }
        notes.forEach { (p, t) -> File(root, p).also { it.parentFile?.mkdirs() }.writeText(t) }
        return VaultRef("v-$name", name, VaultKind.LOCAL, root.absolutePath, root.absolutePath, notes.size)
    }

    protected fun open(name: String, vararg notes: Pair<String, String>): VaultRef = folder(name, *notes).also {
        vm.openVault(it)
        settle()
    }

    /** Opens the folder [name] on the storage of the phone. Its files are in "sdcard/<name>". */
    protected fun pick(name: String, vararg notes: Pair<String, String>): VaultRef {
        folder("sdcard/$name", *notes)
        val at = app.phone.tree(name).toString()
        return VaultRef("v-$name", name, VaultKind.SAF, at, at, notes.size).also {
            vm.openVault(it)
            settle()
        }
    }

    /** The text of a file on disk, or null when it is not there. */
    protected fun disk(vault: String, path: String): String? = File(dir, "$vault/$path").takeIf { it.isFile }?.readText()

    /** All files of a folder, also the ones that Quire does not show. */
    protected fun all(vault: String): List<String> = File(dir, vault).let { root ->
        root.walkTopDown().filter { it.isFile }.map { it.relativeTo(root).path }.toList().sorted()
    }

    /** The names in the trash of a folder. */
    protected fun trash(vault: String): List<String> = File(dir, "$vault/.trash").list()?.sorted() ?: emptyList()

    /** Types [text] over the whole active note, with the caret at the end. */
    protected fun type(text: String) = vm.onEditorChange(vm.docKey, TextFieldValue(text, TextRange(text.length)))

    private fun io(): CoroutineDispatcher =
        QuireViewModel::class.java.getDeclaredField("io").also { it.isAccessible = true }.get(vm) as CoroutineDispatcher

    /** Ends the disk work and everything that waits for it, without moving the clock. */
    protected fun settle() {
        var quiet = 0
        while (quiet < 3) {
            val ran = MainQueue.run()
            runBlocking { withContext(io()) {} }
            quiet = if (MainQueue.run() || ran) 0 else quiet + 1
        }
    }

    protected fun pass(ms: Long) = MainQueue.pass(ms) { settle() }

    /** Runs [block] on a slow disk: the disk work that it starts begins only after it. */
    protected fun slowDisk(block: () -> Unit) {
        val gate = CountDownLatch(1)
        CoroutineScope(io()).launch { gate.await() }
        try {
            block()
        } finally {
            gate.countDown()
        }
    }

    /** Waits for work on another thread, such as the making of a key. */
    protected fun until(what: String, ok: () -> Boolean) {
        val end = System.nanoTime() + 10_000_000_000
        while (true) {
            settle()
            if (ok()) return
            if (System.nanoTime() > end) throw AssertionError("This never happened: $what")
            Thread.sleep(1)
        }
    }

    /** Opens [path] and unlocks it with [PASSWORD]. */
    protected fun unlock(path: String) {
        vm.openFile(path)
        vm.unlock(PASSWORD)
        until("the note unlocks") { path in vm.unlocked }
    }

    protected companion object {
        const val PASSWORD = "tiger lily"

        /** [text] sealed with [PASSWORD]. Few [rounds] keep the tests fast. */
        fun sealed(text: String, rounds: Int = 1000): String = Lock.seal(Lock.keyFor(PASSWORD, ByteArray(16) { 7 }, rounds), text)
    }
}
