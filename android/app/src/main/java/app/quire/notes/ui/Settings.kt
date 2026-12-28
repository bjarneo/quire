package app.quire.notes.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.quire.notes.core.Sync
import app.quire.notes.core.SyncField
import app.quire.notes.core.Themes
import app.quire.notes.core.sync.SyncEngine
import app.quire.notes.state.QuireViewModel

/** The field that takes the keyboard comes into view with [margin] over and under it. */
@OptIn(ExperimentalFoundationApi::class)
private class WithMargin(val margin: Float) : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float =
        super.calculateScrollDistance(offset - margin, size + 2 * margin, containerSize)
}

/** The settings on the whole screen: one page with four groups. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun SettingsScreen(vm: QuireViewModel) {
    val c = LocalQ.current
    BackHandler { vm.settingsOpen = false }
    val scroll = rememberScrollState()
    // A failed sync opens the page at the sync settings.
    var syncAt by remember { mutableIntStateOf(-1) }
    LaunchedEffect(vm.settingsAtSync, syncAt) {
        if (vm.settingsAtSync && syncAt >= 0) {
            scroll.scrollTo(syncAt)
            vm.settingsAtSync = false
        }
    }
    Column(
        Modifier
            .fillMaxSize()
            .background(c.bg)
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
            .windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets.ime).only(WindowInsetsSides.Bottom))
    ) {
        Row(Modifier.fillMaxWidth().statusBarsPadding().height(BAR).padding(start = 20.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Txt("Settings", TITLE, c.ink, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.W600)
            IconBtn(QIcons.CLOSE, "Close settings") { vm.settingsOpen = false }
        }
        val margin = with(LocalDensity.current) { 40.dp.toPx() }
        CompositionLocalProvider(LocalBringIntoViewSpec provides remember(margin) { WithMargin(margin) }) {
            Column(
                Modifier.weight(1f).fillMaxWidth().fadeEnds(scroll, c.bg).verticalScroll(scroll).padding(start = 8.dp, end = 8.dp, bottom = 8.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Group("Appearance") { Appearance(vm) }
                Group("Editor") { EditorGroup(vm) }
                Group("Files & links") { FilesGroup(vm) }
                Group("Sync & backup", Modifier.onGloballyPositioned { syncAt = it.positionInParent().y.toInt() }) { SyncGroup(vm) }
            }
        }
    }
}

// ---- Lines -----------------------------------------------------------------------------------

@Composable
private fun Group(title: String, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(modifier.widthIn(max = 560.dp).fillMaxWidth().padding(top = 8.dp, bottom = 24.dp)) {
        Txt(title, BODY, LocalQ.current.ink, Modifier.padding(horizontal = 12.dp, vertical = 8.dp).semantics { heading() }, weight = FontWeight.W600)
        content()
    }
}

@Composable
private fun Name(name: String, note: String?) {
    val c = LocalQ.current
    Column(Modifier.padding(vertical = 8.dp)) {
        Txt(name, BODY, c.ink, lineHeight = 21.sp)
        if (note != null) Txt(note, SMALL, c.mute, Modifier.padding(top = 2.dp), lineHeight = 18.sp)
    }
}

/**
 * One line: its name at the left, with a [note] under it when the name does not say enough, and
 * its control at the right. A wide control goes under the name. The control has an empty space of
 * [bleed] at its sides, which stands outside of the text, so its words line up with the names.
 */
@Composable
private fun Line(name: String, modifier: Modifier = Modifier, note: String? = null, bleed: Dp = 0.dp, control: @Composable () -> Unit) {
    Layout(
        content = {
            Name(name, note)
            Box { control() }
        },
        modifier = modifier.fillMaxWidth().padding(horizontal = 12.dp),
    ) { m, cs ->
        val w = cs.maxWidth
        val out = bleed.roundToPx()
        val gap = 16.dp.roundToPx()
        val least = TOUCH.roundToPx()
        val ctl = m[1].measure(Constraints(maxWidth = w + 2 * out))
        val taken = ctl.width - out + gap
        if (m[0].maxIntrinsicWidth(Constraints.Infinity) + taken <= w || ctl.width <= w * 0.46f) {
            val txt = m[0].measure(Constraints(maxWidth = (w - taken).coerceAtLeast(0)))
            val h = maxOf(txt.height, ctl.height, least)
            layout(w, h) {
                txt.placeRelative(0, (h - txt.height) / 2)
                ctl.placeRelative(w - ctl.width + out, (h - ctl.height) / 2)
            }
        } else {
            val txt = m[0].measure(Constraints(maxWidth = w))
            layout(w, txt.height + ctl.height + 6.dp.roundToPx()) {
                txt.placeRelative(0, 0)
                ctl.placeRelative(-out, txt.height)
            }
        }
    }
}

/** A name over its own content, which takes the whole width. */
@Composable
private fun Block(name: String, note: String? = null, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp).padding(bottom = 8.dp)) {
        Name(name, note)
        content()
    }
}

/** A line with a switch. A press anywhere on the line changes it. */
@Composable
private fun SwitchLine(name: String, on: Boolean, note: String? = null, onChange: () -> Unit) {
    val src = remember { MutableInteractionSource() }
    val pressed by src.collectIsPressedAsState()
    val press = Modifier
        .clip(ROUND)
        .background(if (pressed) LocalQ.current.act else Color.Transparent)
        .toggleable(on, interactionSource = src, indication = null, role = Role.Switch) { onChange() }
    Line(name, press, note) { Knob(on) }
}

/** A line with a value side by side with the others. */
@Composable
private fun <T> SegmentLine(name: String, value: T, vararg all: Pair<T, String>, set: (T) -> Unit) {
    Line(name, bleed = SEG_PAD) { Segmented(all.map { (v, words) -> SegOpt(words, v == value) { set(v) } }) }
}

/**
 * A line with a value from a list. A press anywhere on the line opens the list in a menu, which
 * starts near the value at [index].
 */
@Composable
private fun SelectLine(
    name: String,
    value: String,
    note: String? = null,
    index: Int = 0,
    width: Dp = 232.dp,
    family: FontFamily = QFonts.sans,
    before: (@Composable () -> Unit)? = null,
    list: @Composable (close: () -> Unit) -> Unit,
) {
    val c = LocalQ.current
    var open by remember { mutableStateOf(false) }
    Line(name, Modifier.tap(ROUND, role = Role.DropdownList) { open = true }, note) {
        Row(Modifier.height(CONTROL).widthIn(max = 220.dp), verticalAlignment = Alignment.CenterVertically) {
            before?.invoke()
            Txt(value, BODY, c.mute, Modifier.weight(1f, fill = false).padding(start = if (before == null) 0.dp else 8.dp, end = 4.dp), family = family, maxLines = 1)
            // The point of the arrow stands in from the edge of its box, so the box goes out by that much.
            QIcon(QIcons.DOWN, 16.dp, c.mute, Modifier.offset(x = 4.dp))
        }
        if (open) {
            val start = with(LocalDensity.current) { (TOUCH * (index - 3).coerceAtLeast(0)).roundToPx() }
            Menu({ open = false }, right = true, width = width, start = start) { list { open = false } }
        }
    }
}

// ---- Appearance ------------------------------------------------------------------------------

@Composable
private fun Appearance(vm: QuireViewModel) {
    val s = vm.settings
    SegmentLine("Mode", s.theme, "light" to "Light", "dark" to "Dark", "system" to "Match system") { v -> vm.updateSettings { it.copy(theme = v) } }
    ThemeLine(vm, dark = false)
    ThemeLine(vm, dark = true)
    AccentBlock(vm)
    SegmentLine("Preview font", s.previewFont, "serif" to "Serif", "sans" to "Sans") { v -> vm.updateSettings { it.copy(previewFont = v) } }
}

/** The theme for light or for dark mode. */
@Composable
private fun ThemeLine(vm: QuireViewModel, dark: Boolean) {
    val accent = vm.settings.accent
    val all = remember(dark, accent) { Themes.list.filter { it.dark == dark }.map { it to QColors.of(Themes.themed(it.id, dark, accent)) } }
    val at = all.indexOfFirst { it.first.id == vm.themeId(dark) }.coerceAtLeast(0)
    SelectLine(if (dark) "Dark theme" else "Light theme", all[at].first.name, index = at, before = { Swatch(all[at].second) }) { close ->
        all.forEachIndexed { i, (t, q) ->
            MenuItem(t.name, on = i == at, before = { Swatch(q) }) {
                close()
                vm.pickTheme(t.id, dark)
            }
        }
    }
}

/** A theme in small: its page with a dot of its accent. */
@Composable
private fun Swatch(q: QColors) {
    val shape = RoundedCornerShape(5.dp)
    Box(Modifier.size(20.dp).background(q.bg, shape).border(1.dp, LocalQ.current.ring, shape), contentAlignment = Alignment.Center) {
        Box(Modifier.size(8.dp).background(q.acc, CircleShape))
    }
}

/** The accent: the one of the theme, a set of colours, or any #rrggbb value. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AccentBlock(vm: QuireViewModel) {
    val c = LocalQ.current
    val current = vm.settings.accent.trim().lowercase()
    val own = remember(vm.themeId(c.dark), c.dark) { QColors.of(Themes.themePal(vm.themeId(c.dark), c.dark)).acc }
    var typed by remember { mutableStateOf(vm.settings.accent) }
    Txt("Accent colour", BODY, c.ink, Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 12.dp))
    FlowRow(Modifier.fillMaxWidth().selectableGroup(), itemVerticalAlignment = Alignment.CenterVertically) {
        Themes.accents.forEach { (hex, name) ->
            val on = current == hex
            val fill = remember(hex, own) { if (hex.isEmpty()) own else Color(Themes.parseAccent(hex)!!.argb()) }
            // The dots line up with the names, and each one takes a press on its whole box.
            Box(
                Modifier
                    .size(TOUCH)
                    .pick(on, CircleShape) {
                        typed = hex
                        vm.setAccent(hex)
                    }
                    .semantics { contentDescription = name }
                    .drawBehind {
                        val r = 12.dp.toPx()
                        if (on) {
                            drawCircle(c.ink, r + 5.dp.toPx())
                            drawCircle(c.bg, r + 3.dp.toPx())
                        }
                        drawCircle(fill, r)
                    }
            )
        }
        val bad = typed.isNotBlank() && Themes.parseAccent(typed) == null
        Field(typed, "Accent colour", "#7a4fba", Modifier.padding(start = 12.dp).width(116.dp), bad = bad, keyboard = plainText) { v ->
            typed = v
            val t = v.trim().lowercase()
            if (t.isEmpty()) {
                vm.setAccent("")
            } else if (Themes.parseAccent(t) != null) {
                vm.setAccent(if (t.startsWith("#")) t else "#$t")
            }
        }
    }
}

/** The keyboard for an address or a key, without corrections. */
private val plainText = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri)

// ---- Editor ----------------------------------------------------------------------------------

private val editorFonts = listOf("plex" to "IBM Plex Mono", "courier" to "Courier Prime", "spline" to "Spline Sans Mono")

@Composable
private fun EditorGroup(vm: QuireViewModel) {
    val c = LocalQ.current
    val s = vm.settings
    val font = editorFonts.find { it.first == s.font } ?: editorFonts[0]
    SelectLine("Font", font.second, family = QFonts.editor(font.first)) { close ->
        editorFonts.forEach { (id, name) ->
            MenuItem(name, on = id == font.first, family = QFonts.editor(id)) {
                close()
                vm.updateSettings { it.copy(font = id) }
            }
        }
    }
    Line("Font size", bleed = 17.dp) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconBtn(QIcons.MINUS, "Smaller") { vm.updateSettings { it.copy(size = maxOf(12, it.size - 1)) } }
            Txt(s.size.toString(), BODY, c.ink, Modifier.width(24.dp), centred = true)
            IconBtn(QIcons.PLUS, "Larger") { vm.updateSettings { it.copy(size = minOf(24, it.size + 1)) } }
        }
    }
    SegmentLine("Line width", s.width, "readable" to "Readable", "full" to "Full width") { v -> vm.updateSettings { it.copy(width = v) } }
    SwitchLine("Autocorrect", s.spellcheck) { vm.updateSettings { it.copy(spellcheck = !it.spellcheck) } }
    SwitchLine("Enter continues a list", s.continueLists) { vm.updateSettings { it.copy(continueLists = !it.continueLists) } }
    SwitchLine("Focus mode dims the other paragraphs", s.dimFocus) { vm.updateSettings { it.copy(dimFocus = !it.dimFocus) } }
    SwitchLine("Focus mode centres the current line", s.typewriter) { vm.updateSettings { it.copy(typewriter = !it.typewriter) } }
}

// ---- Files & links ---------------------------------------------------------------------------

@Composable
private fun FilesGroup(vm: QuireViewModel) {
    val s = vm.settings
    Line("Folder", note = vm.vault?.let { vm.shortPath(it) }) { QuietButton("Switch folder…") { vm.goWelcome() } }
    val folders = vm.folderList()
    // The folder can be gone. New notes go in the root then.
    val folder = s.newFolder.takeIf { it in folders } ?: ""
    SelectLine("New notes go in", folder.ifEmpty { "Folder root" }, index = folders.indexOf(folder) + 1) { close ->
        FolderPick(vm, folder) { v ->
            close()
            vm.updateSettings { it.copy(newFolder = v) }
        }
    }
    SwitchLine("Update links when you rename a note", s.updateLinks) { vm.updateSettings { it.copy(updateLinks = !it.updateLinks) } }
    // A debug build cannot install a release, so it has no update line.
    if (vm.updatesAllowed) {
        SwitchLine("Check for updates", s.checkUpdates, "This is version ${vm.appVersion}. Quire asks GitHub when it starts and every 6 hours.") { vm.setCheckUpdates(!s.checkUpdates) }
        Row(
            Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 2.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            QuietButton(if (vm.checking) "Checking…" else "Check now") { vm.checkNow() }
            if (vm.update != null) UpdateButton(vm)
            vm.updateNote?.let { Txt(it, SMALL, LocalQ.current.mute, Modifier.weight(1f), lineHeight = 18.sp) }
        }
    }
    Line("Sample notes", note = "Restore puts Field Notes back as it was at the start.") { QuietButton("Restore") { vm.resetSample() } }
}

// ---- Sync & backup ---------------------------------------------------------------------------

@Composable
private fun SyncGroup(vm: QuireViewModel) {
    val c = LocalQ.current
    val sy = vm.settings.sync
    val pid = sy.provider
    val none = pid == "none"
    val at = Sync.providers.indexOfFirst { it.id == pid }.coerceAtLeast(0)
    SelectLine(
        "Storage", Sync.providers[at].name, index = at, width = 260.dp,
        note = if (none) "Your notes always stay on this phone. Sync keeps a copy in storage that you control." else null,
    ) { close ->
        Sync.providers.forEach { p ->
            MenuItem(p.name, on = p.id == pid) {
                close()
                vm.selectProvider(p.id)
            }
        }
    }
    if (none) return

    val cfg = vm.syncCfg()
    val st = vm.syncStatus
    Sync.spec(pid, cfg, vm.vault?.name ?: "").forEach { f ->
        // The remote folder belongs to the open notes folder, so its field does too.
        key(if (f.key == "prefix") "sync:prefix:${vm.vault?.id}" else "sync:$pid:${f.key}") { SyncLine(vm, f, cfg, f.key in st.missing) }
    }
    SegmentLine("When to sync", sy.whenSync, "save" to "On save", "interval" to "Every 5 min", "manual" to "Manually") { vm.setWhen(it) }
    SwitchLine("Encrypt before upload", sy.encrypt, "The storage then holds only text that nobody can read without your passphrase.") { vm.toggleEncrypt() }
    if (sy.encrypt) {
        Block("Passphrase", "If you lose it, nobody can read the copy.") {
            SecretField(vm, "pass", "Passphrase", sy.pass, "At least 12 characters", false) { vm.setPass(it) }
        }
    }

    val err = vm.syncError
    val (msg, color) = when {
        st.state == "idle" && sy.connected && err != null -> "The last sync failed. $err" to c.err
        st.state == "idle" && sy.connected ->
            (sy.lastSync?.let { "Connected. Last synced ${SyncEngine.ago(it, vm.syncClock)}." } ?: "Connected. Not synced yet.") to c.ink
        st.state == "idle" -> "Not connected yet." to c.ink
        st.state == "error" -> st.msg to c.err
        else -> st.msg to c.ink
    }
    Column(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 16.dp)) {
        Txt(msg, BODY, color, lineHeight = 22.sp)
        // Before the first connection the test is the next step. After it, the sync is.
        Row(Modifier.padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val test = if (vm.syncTesting) "Testing…" else "Test connection"
            if (sy.connected) {
                PrimaryButton(if (vm.syncBusy) "Syncing…" else "Sync now") { if (!vm.syncBusy) vm.syncNow() }
                QuietButton(test) { vm.testSync() }
            } else {
                PrimaryButton(test) { vm.testSync() }
            }
        }
        Txt("Quire keeps the keys in the Android Keystore, and never in the notes folder.", SMALL, c.mute, Modifier.padding(top = 16.dp), lineHeight = 18.sp)
    }
}

/** One line of the form of a provider. */
@Composable
private fun SyncLine(vm: QuireViewModel, f: SyncField, cfg: Map<String, String>, bad: Boolean) {
    val c = LocalQ.current
    val v = if (f.type == "read") f.value else (cfg[f.key] ?: f.def)
    val note = f.hint.ifEmpty { null }
    when (f.type) {
        null -> Block(f.label, note) { Field(v, f.label, f.ph, Modifier.fillMaxWidth(), bad = bad, keyboard = plainText) { vm.setCfg(f.key, it) } }
        "secret" -> Block(f.label, note) { SecretField(vm, f.key, f.label, v, f.ph, bad) { vm.setCfg(f.key, it) } }
        "choice" -> if (f.key == "region") {
            val at = f.opts.indexOfFirst { it.first == v }.coerceAtLeast(0)
            SelectLine(f.label, f.opts[at].second, index = at) { close ->
                f.opts.forEach { (id, words) ->
                    MenuItem(words, on = id == v) {
                        close()
                        vm.setCfg(f.key, id)
                    }
                }
            }
        } else {
            SegmentLine(f.label, v, *f.opts.toTypedArray()) { vm.setCfg(f.key, it) }
        }
        "area" -> Block(f.label, note) {
            val src = remember { MutableInteractionSource() }
            val focused by src.collectIsFocusedAsState()
            val edge = if (bad) c.err else if (focused) c.acc else Color.Transparent
            BasicTextField(
                value = v,
                onValueChange = { vm.setCfg(f.key, it) },
                textStyle = TextStyle(fontFamily = QFonts.plex, fontSize = SMALL, lineHeight = 19.sp, color = c.ink),
                cursorBrush = SolidColor(c.acc),
                keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Ascii),
                interactionSource = src,
                modifier = Modifier.fillMaxWidth().height(112.dp).semantics { contentDescription = f.label },
                decorationBox = { inner ->
                    Box(Modifier.background(c.act, ROUND).border(1.5.dp, edge, ROUND).padding(12.dp)) {
                        if (v.isEmpty()) Txt(f.ph, SMALL, c.hint, family = QFonts.plex, lineHeight = 19.sp)
                        inner()
                    }
                },
            )
        }
        "read" -> Block(f.label) { SelectionContainer { Txt(v, BODY, c.mute, lineHeight = 21.sp) } }
    }
}

/** A field for a secret. The button at its end shows the text, or hides it again. */
@Composable
private fun SecretField(vm: QuireViewModel, key: String, label: String, value: String, hint: String, bad: Boolean, onChange: (String) -> Unit) {
    val shown = key in vm.reveal
    Field(
        value, label, hint, Modifier.fillMaxWidth(), bad = bad, secret = !shown,
        keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = if (shown) KeyboardType.Ascii else KeyboardType.Password),
        end = {
            Box(
                Modifier
                    .height(CONTROL)
                    .tap(ROUND) { vm.reveal = if (shown) vm.reveal - key else vm.reveal + key }
                    .semantics { contentDescription = "${if (shown) "Hide" else "Show"} $label" }
                    .padding(horizontal = 14.dp),
                contentAlignment = Alignment.Center,
            ) { Txt(if (shown) "Hide" else "Show", BODY, LocalQ.current.hint, maxLines = 1) }
        },
        onChange = onChange,
    )
}
