package app.quire.notes.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class ThemesTest {
    private fun contrast(a: Rgb, b: Rgb) = Rgb.contrast(a, b)
    private fun hex(c: Rgb) = String.format("#%06x", c.argb() and 0xffffff)

    @Test
    fun everyThemeReads() {
        assertEquals(14, Themes.list.size)
        assertEquals(6, Themes.list.count { !it.dark })
        assertEquals(listOf("paper", "white"), Themes.list.filter { !it.dark }.take(2).map { it.id })
        assertEquals(listOf("ink", "black"), Themes.list.filter { it.dark }.take(2).map { it.id })
        for (t in Themes.list) {
            val p = Themes.themePal(t.id, t.dark)
            assertEquals(t.id, t.dark, p.dark)
            // WCAG AA asks 4.5 for small text: the ink, the labels, the links and the errors.
            for ((what, c) in listOf("ink" to p.ink, "ink2" to p.ink2, "mute" to p.mute, "accent" to p.acc, "error" to p.err)) {
                assertTrue("${t.id} $what ${contrast(c, p.bg)}", contrast(c, p.bg) >= 4.5f)
            }
        }
    }

    /** The quiet text of a menu reads at rest and under a finger, and still looks quieter than the ink. */
    @Test
    fun theQuietTextOfAMenuReads() {
        for (t in Themes.list) {
            for (accent in listOf("", "#ffd75e")) {
                val p = Themes.themed(t.id, t.dark, accent)
                val h = Themes.hint(p)
                val pressed = { c: Rgb -> c.blend(p.act.alpha(1f), p.act.a) }
                for ((what, ground) in listOf("menu" to pressed(p.raised), "page" to pressed(p.bg), "raised" to p.raised)) {
                    assertTrue("${t.id} on $what ${contrast(h, ground)}", contrast(h, ground) >= 4.5f)
                }
                assertTrue("${t.id} is as loud as the ink", contrast(p.ink, p.raised) >= 1.25f * contrast(h, p.raised))
            }
        }
    }

    /**
     * Every tone of every theme is the tone of the desktop app. The desktop test
     * `the_android_app_has_the_same_tones` writes the file. The last bit of a channel can differ.
     */
    @Test
    fun theTonesAreTheTonesOfTheDesktop() {
        val lines = javaClass.getResource("/tones.txt")!!.readText().trim().lines()
        val names = lines.first().split(" ").drop(1)
        assertEquals(Themes.list.size + 2, lines.size - 1)
        for (line in lines.drop(1)) {
            val parts = line.split(" ")
            val (id, accent) = parts[0].substringBefore("#") to parts[0].substringAfter("#", "")
            val p = Themes.themed(id, Themes.def(id)!!.dark, accent)
            val mine = listOf(
                p.bg, p.side, p.ink, p.ink2, p.mute, p.mark, p.line, p.hover, p.act, p.acc, p.soft, p.code, p.err, p.button,
                p.buttonHover, p.linkLine, p.onAcc, p.sel, p.selEditor, p.scrimPalette, p.scrimSettings, p.raised, p.ring, p.shade,
            )
            assertEquals(names.size, mine.size)
            for (i in names.indices) {
                val want = parts[i + 1].toLong(16).toInt()
                val got = mine[i].argb()
                val far = listOf(24, 16, 8, 0).maxOf { kotlin.math.abs((want ushr it and 0xff) - (got ushr it and 0xff)) }
                assertTrue("${parts[0]} ${names[i]}: ${String.format("%08x", got)} is not ${parts[i + 1]}", far <= 1)
            }
        }
    }

    @Test
    fun paperAndInkKeepTheirPalettes() {
        val p = Themes.themePal("paper", false)
        assertEquals("#f8f5ef", hex(p.bg))
        assertEquals("#e1dbcf", hex(p.line))
        assertEquals("#7a4fba", hex(p.acc))
        assertEquals("#7d52bd", hex(p.button))
        assertEquals(0x0F463214, p.hover.argb())
        val i = Themes.themePal("ink", true)
        assertEquals("#1f1d1a", hex(i.bg))
        assertEquals("#b597e8", hex(i.acc))
        assertEquals("#2f2839", hex(i.soft))
        // An unknown id gives Paper or Ink.
        assertSame(Themes.PAPER, Themes.themePal("omarchy", false))
        assertSame(Themes.INK, Themes.themePal("nope", true))
    }

    @Test
    fun builtThemesMixTheirTones() {
        val t = Themes.def("nord")!!
        val p = Themes.themePal("nord", true)
        val bg = Rgb.of(t.colors[0])
        val ink = Rgb.of(t.colors[2])
        val acc = Rgb.of(t.colors[6])
        assertEquals(bg.blend(ink, 0.1f), p.line)
        assertEquals(bg.blend(ink, 0.045f), p.code)
        assertEquals(ink.alpha(0.05f), p.hover)
        assertEquals(ink.alpha(0.08f), p.act)
        assertEquals(acc, p.button)
        assertEquals(acc.mix(Rgb.BLACK, 0.14f), p.buttonHover)
        assertEquals(bg.blend(acc, 0.14f), p.soft)
        assertEquals(acc.alpha(0.4f), p.linkLine)
        assertEquals(acc.alpha(0.22f), p.sel)
        assertEquals(acc.alpha(0.26f), p.selEditor)
        assertEquals(Rgb.BLACK.alpha(0.42f), p.scrimSettings)
        assertEquals(bg.blend(ink, 0.05f), p.raised)
        // Black reads better than white on the light blue of Nord.
        assertEquals(Rgb.BLACK, p.onAcc)
        val light = Themes.themePal("solarized-light", false)
        val lb = Rgb.of("#fdf6e3")
        assertEquals(lb.blend(Rgb.of("#073642"), 0.12f), light.line)
        assertEquals(lb.blend(Rgb.of("#268bd2"), 0.11f), light.soft)
        assertEquals(0.22f, light.scrimSettings.a)
    }

    @Test
    fun aDarkAccentGetsLighterOnADarkTheme() {
        val p = Themes.themed("ink", true, "#3a1f6e")
        assertTrue(contrast(p.acc, p.bg) >= 4.5f)
        assertTrue("the text accent moved toward white", p.acc.luminance() > Rgb.of("#3a1f6e").luminance())
        assertEquals("#3a1f6e", hex(p.button))
        assertEquals(Rgb.WHITE, p.onAcc)
        // A light accent on Paper gets darker for text, and the button keeps the raw colour.
        val q = Themes.themed("paper", false, "#ffd75e")
        assertTrue(contrast(q.acc, q.bg) >= 4.5f)
        assertEquals("#ffd75e", hex(q.button))
        assertEquals(Rgb.BLACK, q.onAcc)
        // No accent gives the theme as it is.
        assertSame(Themes.themePal("nord", true), Themes.themed("nord", true, ""))
        assertSame(Themes.themePal("nord", true), Themes.themed("nord", true, "not a colour"))
    }

    @Test
    fun parseAccentTakesTheSameInputsAsTheDesktop() {
        assertNotNull(Themes.parseAccent("#abc"))
        assertNotNull(Themes.parseAccent("12ab9f"))
        assertNotNull(Themes.parseAccent("  #12AB9F "))
        assertNull(Themes.parseAccent("#12ab9"))
        assertNull(Themes.parseAccent("blue"))
        assertNull(Themes.parseAccent(""))
        assertNull(Themes.parseAccent("#"))
        assertNull(Themes.parseAccent("#12ab9fff"))
        assertNull(Themes.parseAccent("#ggg"))
        assertEquals(Rgb.of("#aabbcc"), Themes.parseAccent("abc"))
        for ((h, _) in Themes.accents.drop(1)) assertEquals(h, hex(Themes.parseAccent(h)!!))
    }
}
