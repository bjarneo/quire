package app.quire.notes.ui

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.SystemClock
import android.speech.RecognizerIntent
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.windowInsetsTopHeight
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.rememberDrawerState
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draganddrop.DragAndDropEvent
import androidx.compose.ui.draganddrop.DragAndDropTarget
import androidx.compose.ui.draganddrop.mimeTypes
import androidx.compose.ui.draganddrop.toAndroidDragEvent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.quire.notes.core.Fmt
import app.quire.notes.core.Md
import app.quire.notes.core.Paths
import app.quire.notes.state.Mode
import app.quire.notes.state.QuireViewModel
import java.text.NumberFormat
import kotlinx.coroutines.flow.drop

@Composable
fun VaultScreen(vm: QuireViewModel) {
    val c = LocalQ.current
    val drawer = rememberDrawerState(DrawerValue.Closed)
    LaunchedEffect(vm.drawerOpen) { if (vm.drawerOpen) drawer.open() else drawer.close() }
    LaunchedEffect(drawer) {
        snapshotFlow { drawer.currentValue }.collect { if (it == DrawerValue.Closed && vm.drawerOpen) vm.drawerOpen = false }
    }
    // The drawer drops its panels while it is closed, so the places of its long lists live here.
    val tree = rememberLazyListState()
    val hits = rememberLazyListState()
    // New search results start at the top. scrollToItem measures the list at once, which restarts
    // the keyboard and loses letters, so this waits for the next layout.
    LaunchedEffect(hits) { snapshotFlow { vm.query }.drop(1).collect { if (hits.canScrollBackward) hits.requestScrollToItem(0) } }
    // A note menu action from the drawer, such as Rename, runs when the drawer is closed.
    LaunchedEffect(drawer) {
        snapshotFlow { vm.afterDrawer != null && drawer.currentValue == DrawerValue.Closed && !drawer.isAnimationRunning }
            .collect { if (it) vm.runAfterDrawer() }
    }
    BackHandler(enabled = vm.focus || vm.renaming || vm.drawerOpen || vm.vaultMenu || vm.outlineOpen) { vm.onBack() }

    // Insert image opens the photo picker of Android, for images only.
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) vm.insertImages(listOf(uri))
    }
    LaunchedEffect(vm.pickImage) {
        if (vm.pickImage) {
            vm.pickImage = false
            picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
        }
    }

    // Dictate opens the voice input of Android. Its words go in at the caret.
    val voice = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val words = r.data?.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS)?.firstOrNull()
        if (r.resultCode == Activity.RESULT_OK && words != null) vm.insertDictation(words) else vm.pendingEditorFocus = true
    }
    LaunchedEffect(vm.dictate) {
        if (vm.dictate) {
            vm.dictate = false
            try {
                voice.launch(voiceIntent())
            } catch (e: ActivityNotFoundException) {
                vm.flash("This phone has no voice input.")
            }
        }
    }

    // A layer on top of the editor takes the focus away, so the keyboard and the caret handles close.
    val focusManager = LocalFocusManager.current
    LaunchedEffect(vm.settingsOpen, vm.outlineOpen) {
        if (vm.settingsOpen || vm.outlineOpen) focusManager.clearFocus(force = true)
    }

    // The focus of the text. After a new name, the caret goes on to the text.
    val text = remember { FocusRequester() }
    BoxWithConstraints(Modifier.fillMaxSize().background(c.bg)) {
        val screenH = maxHeight
        ModalNavigationDrawer(
            drawerState = drawer,
            gesturesEnabled = drawer.isOpen,
            scrimColor = c.scrim,
            drawerContent = {
                ModalDrawerSheet(
                    modifier = Modifier.width(300.dp),
                    drawerShape = RoundedCornerShape(topEnd = 16.dp, bottomEnd = 16.dp),
                    drawerContainerColor = c.raised,
                    drawerContentColor = c.ink,
                    drawerTonalElevation = 0.dp,
                ) {
                    // Compose the panels only while the drawer shows, so typing stays fast.
                    if (drawer.isOpen || drawer.isAnimationRunning || vm.drawerOpen) Sidebar(vm, tree, hits)
                }
            },
        ) {
            Column(
                Modifier
                    .fillMaxSize()
                    .background(c.bg)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
                    .windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets.ime).only(WindowInsetsSides.Bottom))
            ) {
                val density = LocalDensity.current
                val ime = WindowInsets.ime
                val clock = WindowInsets.statusBars
                val keyboard by remember(density) { derivedStateOf { ime.getBottom(density) > 0 } }
                // In landscape, the keyboard leaves a few lines of room. The text gets all of it.
                val noRoom by remember(density, screenH) {
                    derivedStateOf { keyboard && with(density) { screenH.roundToPx() - ime.getBottom(this) - clock.getTop(this) < 200.dp.roundToPx() } }
                }
                val low = noRoom && !vm.renaming
                if (!vm.focus && !low) TitleLine(vm, text)
                Box(
                    Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .then(if (low) Modifier.statusBarsPadding() else Modifier)
                        .imageDrop(vm)
                ) { NoteArea(vm, screenH, low, text) }
                // The format buttons sit on the keyboard while the editor has the focus.
                if (vm.active != null && vm.mode == Mode.Source && vm.editorFocused && keyboard && !low) FormatLine(vm)
            }
        }
        if (vm.outlineOpen && vm.active != null) OutlineSheet(vm)
        if (vm.lockDialog && vm.active != null) LockDialog(vm)
    }
}

// ---- The title line --------------------------------------------------------------------------

/** The height of the line at the top of the note, the drawer, the palette and the settings. */
val BAR = 56.dp

/** The top line: the drawer, the names of the open notes, and three buttons. */
@Composable
private fun TitleLine(vm: QuireViewModel, text: FocusRequester) {
    val c = LocalQ.current
    val focusManager = LocalFocusManager.current
    val active = vm.active
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().height(BAR).padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconBtn(QIcons.SIDEBAR, "Show sidebar") {
            focusManager.clearFocus(force = true)
            vm.drawerOpen = true
        }
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            when {
                active != null && vm.renaming -> RenameField(vm, text)
                active != null -> OpenNotes(vm, active)
                else -> Txt(vm.vault?.name ?: "", BODY, c.mute, Modifier.padding(horizontal = 8.dp), maxLines = 1)
            }
        }
        if (vm.showUpdate()) UpdateButton(vm)
        IconBtn(QIcons.PLUS, "New note") { vm.newNote() }
        if (active != null) {
            // One button flips between the source and the preview. Its icon shows where it goes.
            val source = vm.mode == Mode.Source
            if (!vm.noteLocked(active)) {
                IconBtn(if (source) QIcons.EYE else QIcons.PENCIL, if (source) "Show preview" else "Show source") { vm.toggleMode() }
            }
            MoreButton(vm, active)
        }
    }
}

/** The button of the note menu. A dot on it says that the last sync failed. */
@Composable
private fun MoreButton(vm: QuireViewModel, active: String) {
    var menu by remember { mutableStateOf(false) }
    val failed = vm.syncLabel()?.third == true
    Box {
        IconBtn(QIcons.MORE, if (failed) "More, the last sync failed" else "More", dot = if (failed) LocalQ.current.err else null) { menu = true }
        if (menu) NoteMenu(vm, active, MenuFrom.Bar) { menu = false }
    }
}

/** The names of the open notes, in a row that scrolls. The name of the note on screen is in view. */
@Composable
private fun OpenNotes(vm: QuireViewModel, active: String) {
    val state = rememberLazyListState()
    val tabs = vm.tabs.filter { it in vm.files }
    val margin = with(LocalDensity.current) { 16.dp.roundToPx() }
    var placed by remember { mutableStateOf(false) }
    BoxWithConstraints {
        val most = maxWidth
        // A button that comes or goes in the title line also changes the room for the names.
        LaunchedEffect(active, tabs.size, most) {
            val i = tabs.indexOf(active)
            if (i < 0) return@LaunchedEffect
            val info = state.layoutInfo
            val item = info.visibleItemsInfo.find { it.index == i }
            // An edge that hides more names fades, so a name there is not in view yet.
            val from = if (i == 0) 0 else margin
            val to = info.viewportEndOffset - if (i == tabs.lastIndex) 0 else margin
            val fits = item != null && item.offset >= from && item.offset + item.size <= to
            // At the start, the name is in its place at once. Later, the row moves to it.
            val off = if (i == 0) 0 else -margin
            if (!fits && placed) state.animateScrollToItem(i, off) else if (!fits) state.scrollToItem(i, off)
            placed = true
        }
        LazyRow(state = state, modifier = Modifier.fillMaxWidth().fadeSides(state), verticalAlignment = Alignment.CenterVertically) {
            items(tabs, key = { it }) { p -> OpenNote(vm, p, p == active, most) }
        }
    }
}

/**
 * The name of an open note. A tap opens the note. On the name of the note on screen, a tap changes
 * the name. A long-press opens the menu of the note.
 */
@Composable
private fun OpenNote(vm: QuireViewModel, path: String, on: Boolean, most: Dp) {
    val c = LocalQ.current
    var menu by remember(path) { mutableStateOf(false) }
    val src = remember { MutableInteractionSource() }
    val pressed by src.collectIsPressedAsState()
    Box(
        Modifier
            .height(TOUCH)
            .widthIn(max = most)
            .combinedClickable(
                interactionSource = src, indication = null, role = Role.Tab,
                onClickLabel = if (on) "Rename" else "Open", onLongClickLabel = "Show the menu", onLongClick = { menu = true },
            ) { if (on) vm.startRename() else vm.openFile(path) }
            .semantics { selected = on },
        contentAlignment = Alignment.CenterStart,
    ) {
        Box(Modifier.height(40.dp).background(if (pressed) c.act else Color.Transparent, ROUND).padding(horizontal = 8.dp), contentAlignment = Alignment.Center) {
            Txt(Md.base(path), BODY, if (on) c.ink else c.mute, weight = if (on) FontWeight.W500 else FontWeight.W400, maxLines = 1)
        }
        if (menu) NoteMenu(vm, path, MenuFrom.Name) { menu = false }
    }
}

/** The field for a new name, in the place of the names. Enter gives the name and goes on to the [text]. */
@Composable
private fun RenameField(vm: QuireViewModel, text: FocusRequester) {
    val c = LocalQ.current
    val fr = remember { FocusRequester() }
    var hadFocus by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        try {
            fr.requestFocus()
        } catch (e: IllegalStateException) {
            // Not attached yet.
        }
    }
    BasicTextField(
        value = vm.renameVal,
        onValueChange = { vm.renameVal = it },
        singleLine = true,
        textStyle = TextStyle(fontFamily = QFonts.sans, fontSize = BODY, fontWeight = FontWeight.W500, color = c.ink),
        cursorBrush = SolidColor(c.acc),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done, autoCorrectEnabled = false),
        keyboardActions = KeyboardActions(onDone = {
            // The focus goes straight to the text, so the keyboard stays and no letter gets lost.
            try {
                if (vm.mode == Mode.Source) text.requestFocus()
            } catch (e: IllegalStateException) {
                // The note is locked, so it has no text field.
            }
            vm.commitRename()
        }),
        modifier = Modifier
            .fillMaxWidth()
            .semantics { contentDescription = "Name of the note" }
            .focusRequester(fr)
            .onFocusChanged { if (it.isFocused) hadFocus = true else if (hadFocus) vm.commitRename() },
        decorationBox = { inner ->
            Box(Modifier.height(40.dp).background(c.act, ROUND).padding(horizontal = 8.dp), contentAlignment = Alignment.CenterStart) { inner() }
        },
    )
}

/**
 * The Update button. It shows only when a newer release is out. A press downloads the release and
 * opens the installer. During the download it shows "Updating…" and takes no press.
 */
@Composable
internal fun UpdateButton(vm: QuireViewModel, modifier: Modifier = Modifier) {
    val c = LocalQ.current
    val v = vm.update?.version ?: return
    val help = "Quire $v is out. Select to update."
    Box(
        modifier
            .height(40.dp)
            .tap(ROUND, enabled = !vm.updating) { vm.startUpdate() }
            .semantics { contentDescription = help }
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) { Txt(if (vm.updating) "Updating…" else "Update", BODY, c.acc, weight = FontWeight.W500, maxLines = 1) }
}

// ---- The note --------------------------------------------------------------------------------

@Composable
private fun NoteArea(vm: QuireViewModel, screenH: Dp, low: Boolean, text: FocusRequester) {
    val active = vm.active
    when {
        // A locked note shows the password field in place of its text.
        active != null && vm.noteLocked(active) -> key(active) { LockPanel(vm) }
        active != null && vm.mode == Mode.Source -> key(vm.docKey) { SourceEditor(vm, screenH, text) }
        active != null -> key(vm.docKey) { PreviewPane(vm, screenH) }
        vm.files.isEmpty() -> EmptyFolder(vm)
        else -> NoNote(vm)
    }
    if (active == null) return
    if (vm.focus) {
        if (!low) FocusWords(vm)
    } else if (vm.editorFocused && !vm.noteLocked(active)) {
        vm.caretLink()?.let { (_, name) ->
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomEnd) { LinkButton(vm, name) }
        }
    }
}

/** The button for the link under the caret. A second tap on the link does the same. */
@Composable
private fun LinkButton(vm: QuireViewModel, name: String) {
    val there = Paths.note(vm.names, name) != null
    Box(
        Modifier
            .padding(12.dp)
            .widthIn(max = 280.dp)
            .height(CONTROL)
            .floating(ROUND)
            .tap(ROUND) { vm.openLink(name) }
            .padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) { Txt("${if (there) "Open" else "Create"} “$name”", BODY, LocalQ.current.ink, maxLines = 1) }
}

/** Focus mode: the words of the note at the bottom, and a quiet edge under the clock. */
@Composable
private fun FocusWords(vm: QuireViewModel) {
    val c = LocalQ.current
    val words = remember(vm.editor.text) { Md.words(vm.editor.text) }
    Box(Modifier.fillMaxSize()) {
        // Slow at the far end, then faster. A straight ramp shows its start as an edge.
        val ramp = arrayOf(0f to c.bg.copy(alpha = 0f), 0.5f to c.bg.copy(alpha = 0.36f), 1f to c.bg)
        Column(Modifier.fillMaxWidth()) {
            Spacer(Modifier.fillMaxWidth().windowInsetsTopHeight(WindowInsets.statusBars).background(c.bg))
            Spacer(Modifier.fillMaxWidth().height(24.dp).background(Brush.verticalGradient(*ramp, startY = Float.POSITIVE_INFINITY, endY = 0f)))
        }
        Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Spacer(Modifier.fillMaxWidth().height(48.dp).background(Brush.verticalGradient(*ramp)))
            Box(Modifier.fillMaxWidth().background(c.bg).padding(bottom = 4.dp), contentAlignment = Alignment.Center) {
                Box(Modifier.height(TOUCH).tap(ROUND) { vm.leaveFocus() }.padding(horizontal = 16.dp), contentAlignment = Alignment.Center) {
                    Txt("${count(words)} · tap to leave focus", SMALL, c.mute, maxLines = 1)
                }
            }
        }
    }
}

internal fun num(n: Int): String = NumberFormat.getIntegerInstance().format(n)

/** The number of words in words: "1 word", "262 words". */
internal fun count(n: Int): String = "${num(n)} ${if (n == 1) "word" else "words"}"

/** No note is open: the ways to one. */
@Composable
private fun NoNote(vm: QuireViewModel) {
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp), contentAlignment = Alignment.Center) {
        Column(Modifier.width(220.dp)) {
            MenuItem("Open a note") { vm.openPalette("files") }
            MenuItem("New note") { vm.newNote() }
            MenuItem("Search") { vm.openSearch() }
            MenuItem("All commands") { vm.openPalette("commands") }
        }
    }
}

/** The folder has no notes yet. */
@Composable
private fun EmptyFolder(vm: QuireViewModel) {
    val c = LocalQ.current
    val where = vm.vault?.let { vm.shortPath(it) } ?: ""
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 32.dp, vertical = 24.dp), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 360.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Txt("No notes yet", TITLE, c.ink, weight = FontWeight.W600)
            Txt("Quire saves each note as a plain .md file in $where.", BODY, c.mute, Modifier.padding(top = 8.dp), lineHeight = 22.sp, centred = true)
            PrimaryButton("Write a note", Modifier.padding(top = 24.dp)) { vm.newNote() }
        }
    }
}

// ---- The outline -----------------------------------------------------------------------------

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun OutlineSheet(vm: QuireViewModel) {
    val c = LocalQ.current
    val active = vm.active ?: return
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = false)
    val doc = vm.editor.text
    val heads = remember(doc) { Md.headings(doc) }
    val backlinks = remember(vm.files, active) { Md.backlinks(vm.files, active) }
    val caretLine = remember(doc, vm.editor.selection) {
        var n = 0
        val p = minOf(vm.editor.selection.start, doc.length)
        for (i in 0 until p) if (doc[i] == '\n') n++
        n
    }
    var cur = -1
    if (vm.mode == Mode.Source) heads.forEachIndexed { i, h -> if (h.line <= caretLine) cur = i } else cur = minOf(vm.prevHead, heads.size - 1)
    val minLv = heads.minOfOrNull { it.level } ?: 1
    ModalBottomSheet(
        onDismissRequest = { vm.outlineOpen = false },
        sheetState = sheet,
        shape = RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp),
        containerColor = c.raised,
        contentColor = c.ink,
        scrimColor = c.scrim,
        tonalElevation = 0.dp,
        dragHandle = { Box(Modifier.padding(vertical = 10.dp).size(32.dp, 4.dp).background(c.mark, CircleShape)) },
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(start = 8.dp, end = 8.dp, bottom = 16.dp)
                .navigationBarsPadding()
        ) {
            heads.forEachIndexed { i, h -> OutlineLine(h.text, i == cur, (h.level - minLv) * 16) { vm.jump(h.line) } }
            if (heads.isEmpty()) Quiet("No headings")
            if (backlinks.isNotEmpty()) {
                Txt("Linked from", BODY, c.ink, Modifier.padding(start = 12.dp, end = 12.dp, top = 24.dp, bottom = 4.dp).semantics { heading() }, weight = FontWeight.W600)
                backlinks.forEach { b -> OutlineLine(Md.base(b.path), false, 0) { vm.openFile(b.path) } }
            }
        }
    }
}

@Composable
private fun OutlineLine(text: String, on: Boolean, inset: Int, onClick: () -> Unit) {
    val c = LocalQ.current
    Box(
        Modifier.fillMaxWidth().height(TOUCH).tap(ROUND, onClick = onClick).semantics { selected = on }.padding(start = (12 + inset).dp, end = 12.dp),
        contentAlignment = Alignment.CenterStart,
    ) { Txt(text, BODY, if (on) c.ink else c.hint, weight = if (on) FontWeight.W500 else FontWeight.W400, maxLines = 1) }
}

// ---- The format buttons ----------------------------------------------------------------------

/** One of the formats: a button while the line has room for it, else a line of the menu. */
private class Format(val label: String, val icon: Glyph?, val run: (QuireViewModel) -> Unit)

private val formats = listOf(
    Format("Bold", QIcons.BOLD) { it.format(Fmt.BOLD) },
    Format("Italic", QIcons.ITALIC) { it.format(Fmt.ITALIC) },
    Format("Heading", QIcons.HEADING) { it.format(Fmt.HEADING) },
    Format("Bulleted list", QIcons.BULLETS) { it.format(Fmt.BULLET) },
    Format("Task", QIcons.TASK) { it.format(Fmt.TASK) },
    Format("Link", QIcons.LINK) { it.format(Fmt.LINK) },
    Format("Insert an image", QIcons.IMAGE) { it.requestImagePick() },
    Format("Dictate", QIcons.MIC) { it.requestDictation() },
    Format("Strikethrough", null) { it.format(Fmt.STRIKE) },
    Format("Numbered list", null) { it.format(Fmt.NUMBER) },
    Format("Quote", null) { it.format(Fmt.QUOTE) },
    Format("Code", null) { it.format(Fmt.CODE) },
    Format("Note link", null) { it.format(Fmt.WIKI) },
)

/** The formats on the keyboard. The buttons share the width, and the menu at the end has the others. */
@Composable
private fun FormatLine(vm: QuireViewModel) {
    // Dictate shows only when an app on the phone takes voice input.
    val context = LocalContext.current
    val all = remember {
        val voice = voiceIntent().resolveActivity(context.packageManager) != null
        formats.filter { voice || it.icon != QIcons.MIC }
    }
    BoxWithConstraints(Modifier.widthIn(max = 560.dp).fillMaxWidth().padding(horizontal = 4.dp)) {
        // A button is as wide as a finger needs, so a narrow phone has fewer of them.
        val room = (maxWidth / TOUCH).toInt() - 1
        val (row, menu) = all.withIndex().partition { (i, f) -> i < room && f.icon != null }
        Row(Modifier.fillMaxWidth().height(TOUCH)) {
            row.forEach { (_, f) -> IconBtn(f.icon!!, f.label, Modifier.weight(1f)) { f.run(vm) } }
            MoreFormats(vm, menu.map { it.value }, Modifier.weight(1f))
        }
    }
}

@Composable
private fun MoreFormats(vm: QuireViewModel, list: List<Format>, modifier: Modifier) {
    var open by remember { mutableStateOf(false) }
    // A press on the button also closes the open menu, because it is a press outside of the menu.
    var closed by remember { mutableLongStateOf(0L) }
    val close = {
        open = false
        closed = SystemClock.uptimeMillis()
    }
    Box(modifier) {
        IconBtn(QIcons.MORE, "More formats", Modifier.fillMaxWidth()) { if (SystemClock.uptimeMillis() - closed > 500) open = true }
        if (open) {
            // The menu leaves the focus in the note, so the keyboard stays.
            Menu(close, right = true, width = 200.dp, takesFocus = false) {
                list.forEach { f ->
                    MenuItem(f.label) {
                        close()
                        f.run(vm)
                    }
                }
            }
        }
    }
}

/** The voice input of Android: free speech in the language of the phone. */
private fun voiceIntent() = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
    .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)

/**
 * Takes images that another app drops on the note, in split screen or in desktop mode. They go
 * into attachments/ and get a link at the caret.
 */
@Composable
private fun Modifier.imageDrop(vm: QuireViewModel): Modifier {
    val activity = LocalActivity.current
    val target = remember(vm, activity) {
        object : DragAndDropTarget {
            override fun onDrop(event: DragAndDropEvent): Boolean {
                val drag = event.toAndroidDragEvent()
                // Files from another app need this permission while Quire reads them.
                activity?.requestDragAndDropPermissions(drag)
                val clip = drag.clipData ?: return false
                val uris = (0 until clip.itemCount).mapNotNull { clip.getItemAt(it).uri }
                if (uris.isEmpty()) return false
                vm.insertImages(uris)
                return true
            }
        }
    }
    return dragAndDropTarget(
        shouldStartDragAndDrop = { e -> vm.active != null && e.mimeTypes().any { it.startsWith("image/") } },
        target = target,
    )
}
