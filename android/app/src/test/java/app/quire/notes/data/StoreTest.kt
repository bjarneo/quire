package app.quire.notes.data

import app.quire.notes.state.TestApp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** What Quire keeps between two starts. */
class StoreTest {
    @get:Rule
    val dir = TemporaryFolder()
    private lateinit var app: TestApp

    @Before
    fun start() {
        app = TestApp(dir.root)
    }

    private fun text(key: String) = app.prefs("quire").getString(key, null)
    private fun put(key: String, json: String) = app.prefs("quire").putString(key, json)

    @Test
    fun everySettingComesBack() {
        val all = Settings(
            theme = "system", lightTheme = "sand", darkTheme = "fjord", accent = "#2f6f4f", font = "courier", size = 21,
            width = "full", previewFont = "sans", spellcheck = true, continueLists = false, dimFocus = false,
            typewriter = false, updateLinks = false, newFolder = "Innboks", checkUpdates = false,
            sync = SyncSettings(
                provider = "s3", cfg = mapOf("s3" to mapOf("bucket" to "blåbær", "region" to "eu-west-1")), whenSync = "manual",
                encrypt = true, connected = true, lastSync = 1766400000000, folders = mapOf("v1" to "quire/jobb/"),
            ),
        )
        Store(app).saveSettings(all)
        assertEquals(all, Store(app).loadSettings())
        // The first start has the defaults, and they stay the same through a save.
        put("settings", "{}")
        assertEquals(Settings(), Store(app).loadSettings())
        Store(app).saveSettings(Settings())
        assertEquals(Settings(), Store(app).loadSettings())
    }

    @Test
    fun aSecretStaysOutOfThePlainSettings() {
        val sync = SyncSettings(provider = "s3", cfg = mapOf("s3" to mapOf("bucket" to "b", "secretKey" to "hush")), pass = "hush hush")
        Store(app).saveSettings(Settings(sync = sync))
        assertFalse(text("settings")!!.contains("hush"))
        assertEquals(mapOf("bucket" to "b"), Store(app).loadSettings().sync.cfg["s3"])
    }

    @Test
    fun aBrokenSettingCostsOnlyItself() {
        put(
            "settings",
            """{"theme": "dark", "size": "big", "spellcheck": 3, "sync": {"provider": "s3", "lastSync": "soon",
               "cfg": {"r2": "text", "s3": {"bucket": "b", "region": ["x"]}}, "folders": {"v1": "quire/a/", "v2": {}}}}""",
        )
        val s = Store(app).loadSettings()
        assertEquals("dark", s.theme)
        assertEquals(16, s.size)
        assertEquals("b", s.sync.cfg["s3"]!!["bucket"])
        assertEquals("quire/a/", s.sync.folders["v1"])
        assertEquals(null, s.sync.lastSync)
        for (bad in listOf("", "[]", "{", "null", """{"sync": 1}""", """{"sync": {"cfg": 1, "folders": 1}}""")) {
            put("settings", bad)
            assertEquals(bad, Settings(), Store(app).loadSettings())
        }
    }

    @Test
    fun aBrokenFolderInTheListKeepsTheOthers() {
        val a = VaultRef("v1", "Notater", VaultKind.SAF, "content://tree/1", "/sdcard/Notater", 3)
        val b = VaultRef("v2", "Jobb", VaultKind.LOCAL, "/data/jobb", "/data/jobb", 0)
        Store(app).saveVaults(listOf(a, b))
        assertEquals(listOf(a, b), Store(app).loadVaults())
        put("vaults", text("vaults")!!.dropLast(1) + """, {"id": "v3"}, 7]""")
        assertEquals(listOf(a, b), Store(app).loadVaults())
        put("vaults", "{")
        assertEquals(emptyList<VaultRef>(), Store(app).loadVaults())
    }

    @Test
    fun theOpenTabsAndPinsComeBack() {
        val s = Session(listOf("A.md", "Turer/Økt.md"), "Turer/Økt.md", listOf("Turer/Økt.md"), setOf("Turer"), listOf("A.md"), pinsOpen = false)
        Store(app).saveSession("v1", s)
        assertEquals(s, Store(app).loadSession("v1"))
        Store(app).saveSession("v1", Session())
        assertEquals(Session(), Store(app).loadSession("v1"))
        Store(app).forgetSession("v1")
        assertEquals(Session(), Store(app).loadSession("v1"))
        put("session.v1", """{"tabs": 4}""")
        assertEquals(Session(), Store(app).loadSession("v1"))
    }
}
