package app.quire.notes.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.quire.notes.core.Md
import app.quire.notes.core.Pins
import app.quire.notes.core.SearchResult
import app.quire.notes.state.OpenSel
import app.quire.notes.state.Panel
import app.quire.notes.state.QuireViewModel

private const val ROW_NOTE = 0
private const val ROW_FOLDER = 1
private const val ROW_INPUT = 2
private const val ROW_PINS = 3
private const val ROW_PINNED = 4

private class TreeRow(
    val name: String,
    val path: String,
    val depth: Int,
    val kind: Int,
    val open: Boolean,
) {
    val folder get() = kind == ROW_FOLDER
}

/**
 * The file tree. [inputIn] adds the new-folder field to that folder. The [pinned] notes show in the
 * Pinned group at the top, and not in their folders.
 */
private fun treeRows(
    folders: Collection<String>,
    paths: Collection<String>,
    expanded: Set<String>,
    inputIn: String?,
    pinned: List<String> = emptyList(),
    pinsOpen: Boolean = true,
): List<TreeRow> {
    class Node(val path: String) {
        val folders = HashMap<String, Node>()
        val files = ArrayList<String>()
    }
    val root = Node("")
    fun add(path: String): Node {
        var n = root
        for (part in path.split('/')) {
            n = n.folders.getOrPut(part) { Node(if (n.path.isNotEmpty()) n.path + "/" + part else part) }
        }
        return n
    }
    folders.forEach { add(it) }
    val pins = pinned.toHashSet()
    paths.forEach { p -> if (p !in pins) { val d = Md.dir(p); (if (d.isNotEmpty()) add(d) else root).files.add(p) } }
    val rows = ArrayList<TreeRow>()
    if (pinned.isNotEmpty()) {
        rows.add(TreeRow("Pinned", "pins", 0, ROW_PINS, pinsOpen))
        if (pinsOpen) pinned.forEach { p -> rows.add(TreeRow(Md.base(p), p, 1, ROW_PINNED, false)) }
    }
    fun walk(n: Node, depth: Int) {
        if (inputIn == n.path) rows.add(TreeRow("", n.path, depth, ROW_INPUT, false))
        n.folders.keys.sortedWith { a, b -> Md.collator.compare(a, b) }.forEach { name ->
            val f = n.folders.getValue(name)
            val open = f.path in expanded
            rows.add(TreeRow(name, f.path, depth, ROW_FOLDER, open))
            if (open) walk(f, depth + 1)
        }
        n.files.sortedWith { a, b -> Md.collator.compare(Md.base(a), Md.base(b)) }.forEach { p ->
            rows.add(TreeRow(Md.base(p), p, depth, ROW_NOTE, false))
        }
    }
    walk(root, 0)
    return rows
}

/** A note that the person drags onto a folder. Positions are in root coordinates. */
private class DragState {
    var path by mutableStateOf<String?>(null)
    var pos by mutableStateOf(Offset.Zero)
    var moved by mutableStateOf(false)

    /** Where the new-folder field is. A touch anywhere else in the drawer cancels the field. */
    var fieldBounds by mutableStateOf<Rect?>(null)

    /** Drop targets: folder path to its bounds. "" is the folder name at the top, which stands for the root. */
    val targets = mutableStateMapOf<String, Rect>()

    /** The folder under the finger, or null. The note's own folder does not count. */
    val target: String?
        get() {
            val p = path ?: return null
            if (!moved) return null
            return targets.entries.firstOrNull { it.value.contains(pos) }?.key?.takeIf { it != Md.dir(p) }
        }

    fun clear() {
        path = null
        moved = false
    }
}

// The fill of a row starts at 8 dp, an arrow at 20 dp, and a name at 40 dp.
private val EDGE = 8.dp
private val ARROW = 32.dp
private val STEP = 16.dp

/** The content of the drawer. [tree] and [hits] are the places of the file tree and the search results. */
@Composable
fun Sidebar(vm: QuireViewModel, tree: LazyListState, hits: LazyListState) {
    val v = vm.vault ?: return
    val drag = remember { DragState() }
    var origin by remember { mutableStateOf(Offset.Zero) }
    Box(
        Modifier
            .fillMaxSize()
            .onGloballyPositioned { origin = it.positionInRoot() }
            .pointerInput(vm) {
                // A touch outside the new-folder field takes the focus away from it, so the field cancels.
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                    val at = down.position + origin
                    val field = drag.fieldBounds
                    if (vm.newFolderParent != null && (field == null || !field.contains(at))) vm.cancelNewFolder()
                }
            }
    ) {
        Column(Modifier.fillMaxSize().imePadding()) {
            if (vm.leftPanel == Panel.Search) {
                SearchHead(vm)
                SearchPanel(vm, hits)
            } else {
                FolderHead(vm, v.name, drag)
                FilesPanel(vm, drag, tree)
            }
        }
        // The note under the finger follows it while it moves.
        val dp = drag.path
        if (dp != null && drag.moved) {
            val lift = with(LocalDensity.current) { 56.dp.roundToPx() }
            Box(
                Modifier
                    .offset { IntOffset((drag.pos.x - origin.x).toInt() + 12, (drag.pos.y - origin.y).toInt() - lift) }
                    .widthIn(max = 240.dp)
                    .floating(ROUND, 10.dp)
                    .padding(horizontal = 12.dp, vertical = 8.dp)
            ) { Txt(Md.base(dp), BODY, LocalQ.current.ink, maxLines = 1) }
        }
    }
}

/** The folder name, which opens the menu of the folder, and the search button. A note dropped on the name goes to the root. */
@Composable
private fun FolderHead(vm: QuireViewModel, name: String, drag: DragState) {
    val c = LocalQ.current
    Row(Modifier.fillMaxWidth().height(BAR).padding(horizontal = EDGE), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) {
            Row(
                Modifier
                    .height(TOUCH)
                    .onGloballyPositioned { drag.targets[""] = it.boundsInRoot() }
                    .background(if (drag.target == "") c.soft else Color.Transparent, ROUND)
                    .tap(ROUND) { vm.vaultMenu = true }
                    .padding(start = 12.dp, end = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Txt(name, TITLE, c.ink, Modifier.weight(1f, fill = false), weight = FontWeight.W600, maxLines = 1)
                QIcon(QIcons.DOWN, 16.dp, c.hint, Modifier.padding(start = 4.dp))
            }
            if (vm.vaultMenu) FolderMenu(vm)
        }
        IconBtn(QIcons.SEARCH, "Search", color = c.hint) { vm.openSearch() }
    }
}

@Composable
private fun FolderMenu(vm: QuireViewModel) {
    @Composable
    fun item(label: String, run: () -> Unit) = MenuItem(label) {
        vm.vaultMenu = false
        run()
    }
    Menu({ vm.vaultMenu = false }) {
        item("New folder") { vm.startNewFolder("") }
        item("All commands…") { vm.openPalette("commands") }
        item("Switch folder…") { vm.goWelcome() }
        MenuLine()
        item("Settings") { vm.openSettings() }
    }
}

// ---- The tree --------------------------------------------------------------------------------

@Composable
private fun FilesPanel(vm: QuireViewModel, drag: DragState, list: LazyListState) {
    val inputIn = vm.newFolderParent
    val pinned = remember(vm.pinned, vm.files.keys) { Pins.sorted(vm.pinned, vm.files.keys) }
    val rows = remember(vm.folders, vm.files.keys, vm.expanded, inputIn, pinned, vm.pinsOpen) {
        treeRows(vm.folders, vm.files.keys, vm.expanded, inputIn, pinned, vm.pinsOpen)
    }
    // A pinned note shows its folder only when another pinned note has the same name.
    val twins = remember(pinned) { pinned.groupBy { Md.base(it) }.filterValues { it.size > 1 }.keys }
    val lastPin = rows.indexOfLast { it.kind == ROW_PINS || it.kind == ROW_PINNED }
    // The note or the folder whose menu is open. A pinned note is not in its folder, so one path has one row.
    var menu by remember { mutableStateOf<String?>(null) }
    if (rows.isEmpty()) {
        Quiet("No notes yet", Modifier.padding(horizontal = EDGE))
        return
    }
    // The list keeps its first visible row in place. At its top, a new row over that one must show,
    // such as the group of the first pinned note.
    DisposableEffect(rows) {
        if (!list.canScrollBackward) list.requestScrollToItem(0)
        onDispose { }
    }
    // Lower in the list, the field of a new folder can be out of view.
    LaunchedEffect(inputIn) {
        val i = rows.indexOfFirst { it.kind == ROW_INPUT }
        if (i < 0) return@LaunchedEffect
        withFrameNanos { }
        if (list.layoutInfo.visibleItemsInfo.none { it.index == i }) list.scrollToItem((i - 1).coerceAtLeast(0))
    }
    LazyColumn(Modifier.fillMaxSize().fadeEnds(list, LocalQ.current.raised), state = list, contentPadding = PaddingValues(bottom = 16.dp)) {
        items(rows, key = { r -> listOf("f:", "d:", "n:", "g:", "p:")[r.kind] + r.path }) { r ->
            Column {
                when (r.kind) {
                    ROW_INPUT -> NewFolderRow(vm, r.depth, drag)
                    ROW_PINS -> PinsRow(vm, r, pinned.size)
                    ROW_FOLDER -> FolderRow(vm, r, drag, menu == r.path, { menu = r.path }, { menu = null })
                    else -> NoteRow(
                        vm, r, drag, menu == r.path, { menu = r.path }, { menu = null },
                        if (r.kind == ROW_PINNED && r.name in twins) Pins.folderLabel(r.path) else "",
                    )
                }
                // The Pinned group ends with a space.
                if (lastPin >= 0 && rows.getOrNull(lastPin) === r) Spacer(Modifier.height(16.dp))
            }
        }
    }
}

/** The place of a row at its level in the tree. */
private fun Modifier.level(depth: Int) = padding(start = STEP * depth + ARROW)

/** The arrow of a folder, before its name. It points down while the folder is open. */
@Composable
private fun BoxScope.Arrow(r: TreeRow) {
    val turn by animateFloatAsState(if (r.open) 90f else 0f, tween(120), label = "arrow")
    // The point of the arrow stands at 20 dp, under the first letter of the folder name.
    QIcon(QIcons.RIGHT, 16.dp, LocalQ.current.hint, Modifier.align(Alignment.CenterStart).offset(x = STEP * r.depth + 6.dp).rotate(turn))
}

/** The words of a menu stand under the name of its row. */
@Composable
private fun BoxScope.RowMenu(depth: Int, content: @Composable () -> Unit) {
    Box(Modifier.matchParentSize().padding(start = EDGE + STEP * depth + ARROW - 18.dp)) { content() }
}

@Composable
private fun FolderRow(vm: QuireViewModel, r: TreeRow, drag: DragState, menu: Boolean, openMenu: () -> Unit, closeMenu: () -> Unit) {
    val c = LocalQ.current
    DisposableEffect(r.path) { onDispose { drag.targets.remove(r.path) } }
    Box {
        Box(
            Modifier
                .padding(horizontal = EDGE)
                .fillMaxWidth()
                .height(TOUCH)
                .onGloballyPositioned { drag.targets[r.path] = it.boundsInRoot() }
                .background(if (drag.target == r.path) c.soft else Color.Transparent, ROUND)
                .tap(ROUND, longLabel = "Show the menu", onLongClick = openMenu) { vm.toggleFolder(r.path) }
                .semantics { stateDescription = if (r.open) "Open" else "Closed" },
        ) {
            Arrow(r)
            Row(Modifier.fillMaxSize().level(r.depth), verticalAlignment = Alignment.CenterVertically) {
                RowName(r.name, false)
                // An open folder takes a new note. The menu of a closed folder makes one too.
                if (r.open) IconBtn(QIcons.PLUS, "New note in ${r.name}", size = 16.dp, color = c.hint) { vm.newNote(inFolder = r.path) }
            }
        }
        if (menu) RowMenu(r.depth) { FolderRowMenu(vm, r, closeMenu) }
    }
}

@Composable
private fun FolderRowMenu(vm: QuireViewModel, r: TreeRow, close: () -> Unit) {
    var asking by remember { mutableStateOf(false) }
    val n = vm.notesIn(r.path)
    Menu(close) {
        if (asking) {
            DeleteQuestion("Move ${r.name} and its $n ${if (n == 1) "note" else "notes"} to the trash?", close) { vm.deleteFolder(r.path) }
            return@Menu
        }
        MenuItem("New note here") {
            close()
            vm.newNote(inFolder = r.path)
        }
        MenuItem("New folder here") {
            close()
            vm.startNewFolder(r.path)
        }
        MenuLine()
        MenuItem("Delete folder", color = LocalQ.current.err) {
            // A folder without notes goes at once. A folder with notes asks first.
            if (n == 0) {
                close()
                vm.deleteFolder(r.path)
            } else {
                asking = true
            }
        }
    }
}

/** The name of a row. The note on screen has the ink colour, and the rest is quiet. */
@Composable
private fun RowScope.RowName(name: String, on: Boolean) {
    val c = LocalQ.current
    Txt(name, BODY, if (on) c.ink else c.hint, Modifier.weight(1f), weight = if (on) FontWeight.W500 else FontWeight.W400, maxLines = 1)
}

@Composable
private fun NoteRow(
    vm: QuireViewModel,
    r: TreeRow,
    drag: DragState,
    menu: Boolean,
    openMenu: () -> Unit,
    closeMenu: () -> Unit,
    folder: String,
) {
    val c = LocalQ.current
    val on = r.path == vm.active
    val haptics = LocalHapticFeedback.current
    var coords by remember { mutableStateOf<LayoutCoordinates?>(null) }
    // A scroll starts with a touch too, so the fill waits a moment.
    var pressed by remember { mutableStateOf(false) }
    val fill by animateFloatAsState(if (pressed) 1f else 0f, tween(60, delayMillis = if (pressed) 60 else 0), label = "press")
    val lifted = drag.path == r.path && drag.moved
    Box {
        Row(
            Modifier
                .padding(horizontal = EDGE)
                .fillMaxWidth()
                .height(TOUCH)
                .onGloballyPositioned { coords = it }
                .alpha(if (lifted) 0.45f else 1f)
                .background(c.act.copy(alpha = c.act.alpha * fill), ROUND)
                .semantics(mergeDescendants = true) {
                    role = Role.Button
                    selected = on
                    onClick("Open") { vm.openFile(r.path); true }
                    onLongClick("Show the menu") { openMenu(); true }
                }
                .pointerInput(r.path) {
                    // A tap opens the note. A long-press lifts it: drag it onto a folder, or let go for the menu.
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        pressed = true
                        val slop = viewConfiguration.touchSlop
                        val early: Boolean? = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
                            var result: Boolean? = null
                            while (result == null) {
                                val ev = awaitPointerEvent()
                                val ch = ev.changes.firstOrNull { it.id == down.id }
                                result = when {
                                    ch == null || ch.isConsumed -> false
                                    ch.changedToUp() -> true
                                    (ch.position - down.position).getDistance() > slop -> false
                                    else -> null
                                }
                            }
                            result
                        }
                        pressed = early == null
                        if (early == true) {
                            vm.openFile(r.path)
                            return@awaitEachGesture
                        }
                        if (early == false) return@awaitEachGesture
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                        val at = coords
                        drag.path = r.path
                        drag.moved = false
                        drag.pos = at?.localToRoot(down.position) ?: Offset.Zero
                        while (true) {
                            val ev = awaitPointerEvent()
                            val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
                            if (ch.changedToUp()) {
                                ch.consume()
                                break
                            }
                            if (ch.positionChanged()) {
                                ch.consume()
                                if ((ch.position - down.position).getDistance() > slop) drag.moved = true
                                drag.pos = at?.localToRoot(ch.position) ?: drag.pos
                            }
                        }
                        pressed = false
                        val target = drag.target
                        val moved = drag.moved
                        drag.clear()
                        when {
                            !moved -> openMenu()
                            target != null -> vm.moveNote(r.path, target)
                        }
                    }
                }
                .level(r.depth)
                .padding(end = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RowName(r.name, on)
            if (folder.isNotEmpty()) Txt(folder, SMALL, c.hint, Modifier.padding(start = 8.dp).widthIn(max = 100.dp), maxLines = 1)
        }
        if (menu) RowMenu(r.depth) { NoteMenu(vm, r.path, MenuFrom.Tree, onDismiss = closeMenu) }
    }
}

/** The head of the Pinned group, which opens and closes as a folder does. */
@Composable
private fun PinsRow(vm: QuireViewModel, r: TreeRow, count: Int) {
    val label = "$count pinned ${if (count == 1) "note" else "notes"}"
    Box(
        Modifier
            .padding(horizontal = EDGE)
            .fillMaxWidth()
            .height(TOUCH)
            .tap(ROUND) { vm.togglePinsOpen() }
            .semantics {
                contentDescription = label
                stateDescription = if (r.open) "Open" else "Closed"
            },
    ) {
        Arrow(r)
        Row(Modifier.fillMaxSize().level(0), verticalAlignment = Alignment.CenterVertically) { RowName(r.name, false) }
    }
}

/** The name field for a new folder. Enter makes the folder. Escape or leaving the field cancels. */
@Composable
private fun NewFolderRow(vm: QuireViewModel, depth: Int, drag: DragState) {
    val c = LocalQ.current
    DisposableEffect(Unit) { onDispose { drag.fieldBounds = null } }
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
        value = vm.newFolderName,
        onValueChange = { vm.newFolderName = it },
        singleLine = true,
        textStyle = TextStyle(fontFamily = QFonts.sans, fontSize = BODY, color = c.ink),
        cursorBrush = SolidColor(c.acc),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done, autoCorrectEnabled = false),
        keyboardActions = KeyboardActions(onDone = { vm.commitNewFolder() }),
        modifier = Modifier
            .padding(start = STEP * depth + ARROW, end = EDGE)
            .fillMaxWidth()
            .onGloballyPositioned { drag.fieldBounds = it.boundsInRoot() }
            .semantics { contentDescription = "Folder name" }
            .focusRequester(fr)
            .onFocusChanged { if (it.isFocused) hadFocus = true else if (hadFocus) vm.cancelNewFolder() },
        decorationBox = { inner ->
            Box(Modifier.height(TOUCH).padding(vertical = 3.dp).background(c.act, ROUND).padding(horizontal = 8.dp), contentAlignment = Alignment.CenterStart) {
                if (vm.newFolderName.text.isEmpty()) Txt("Folder name", BODY, c.hint)
                inner()
            }
        },
    )
}

// ---- The search ------------------------------------------------------------------------------

/** The search field in place of the folder name. The words of the last search are selected, so new ones replace them. */
@Composable
private fun SearchHead(vm: QuireViewModel) {
    val c = LocalQ.current
    val fr = remember { FocusRequester() }
    val focusManager = LocalFocusManager.current
    var typed by remember { mutableStateOf(TextFieldValue(vm.query, TextRange(0, vm.query.length))) }
    // A press on a tag changes the words from outside of the field.
    val shown = if (typed.text == vm.query) typed else TextFieldValue(vm.query, TextRange(vm.query.length))
    LaunchedEffect(vm.searchFocusPending) {
        if (vm.searchFocusPending) {
            try {
                fr.requestFocus()
            } catch (e: IllegalStateException) {
                // Not attached yet.
            }
            vm.searchFocusPending = false
        }
    }
    Row(Modifier.fillMaxWidth().height(BAR).padding(start = 20.dp, end = EDGE), verticalAlignment = Alignment.CenterVertically) {
        BasicTextField(
            value = shown,
            onValueChange = {
                typed = it
                vm.query = it.text
            },
            singleLine = true,
            textStyle = TextStyle(fontFamily = QFonts.sans, fontSize = TITLE, color = c.ink),
            cursorBrush = SolidColor(c.acc),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search, autoCorrectEnabled = false),
            keyboardActions = KeyboardActions(onSearch = { focusManager.clearFocus() }),
            modifier = Modifier.weight(1f).semantics { contentDescription = "Search notes" }.focusRequester(fr),
            decorationBox = { inner ->
                Box(Modifier.height(TOUCH), contentAlignment = Alignment.CenterStart) {
                    if (shown.text.isEmpty()) Txt("Search notes", TITLE, c.hint, maxLines = 1)
                    inner()
                }
            },
        )
        IconBtn(QIcons.CLOSE, "Close search", color = c.hint) { vm.closeSearch() }
    }
}

/** The notes that hold the words in the field. Under an empty field it is the list of tags. */
@Composable
private fun SearchPanel(vm: QuireViewModel, list: LazyListState) {
    val c = LocalQ.current
    val q = vm.query.trim()
    val results = remember(vm.files, q) { if (q.isEmpty()) emptyList() else Md.search(vm.files, q) }
    val tags = remember(vm.files) { Md.tags(vm.files) }
    val total = results.sumOf { it.hits.size }
    LazyColumn(Modifier.fillMaxSize().fadeEnds(list, c.raised).padding(horizontal = EDGE), state = list, contentPadding = PaddingValues(bottom = 16.dp)) {
        if (q.isEmpty()) {
            if (tags.isEmpty()) item { Quiet("Search the notes of this folder. A #tag in a note shows here.") }
            items(tags, key = { "#" + it.tag }) { t ->
                Row(
                    Modifier.fillMaxWidth().height(TOUCH).tap(ROUND) { vm.searchTag(t.tag) }.padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    RowName("#" + t.tag, false)
                    Txt(t.n.toString(), SMALL, c.hint)
                }
            }
            return@LazyColumn
        }
        item {
            Quiet(
                if (results.isEmpty()) "No matches"
                else "$total ${if (total == 1) "match" else "matches"} in ${results.size} ${if (results.size == 1) "note" else "notes"}"
            )
        }
        items(results, key = { it.path }) { r -> Result(vm, r) }
    }
}

/** How many matches of a note show their words. */
private const val EXCERPTS = 3

@Composable
private fun Result(vm: QuireViewModel, r: SearchResult) {
    val c = LocalQ.current
    Column(Modifier.padding(bottom = 8.dp)) {
        val first = r.hits.firstOrNull()?.let { OpenSel(it.pos, it.pos + it.len, it.li, forceSource = true, hit = true) }
        Row(
            // The name stands near the words under it.
            Modifier.fillMaxWidth().height(TOUCH).tap(ROUND) { vm.openFile(r.path, first) }.padding(start = 12.dp, end = 12.dp, bottom = 4.dp),
            verticalAlignment = Alignment.Bottom,
        ) {
            RowName(Md.base(r.path), true)
            if (r.hits.size > 1) Txt(r.hits.size.toString(), SMALL, c.hint, Modifier.padding(start = 8.dp))
        }
        r.hits.take(EXCERPTS).forEach { h ->
            val (pre, match, post) = Md.excerpt(h.ln, h.i, h.i + h.len)
            val text = buildAnnotatedString {
                append(pre)
                withStyle(SpanStyle(background = c.soft, color = c.ink)) { append(match) }
                append(post)
            }
            Box(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 40.dp)
                    .tap(ROUND) { vm.openFile(r.path, OpenSel(h.pos, h.pos + h.len, h.li, forceSource = true, hit = true)) }
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                contentAlignment = Alignment.CenterStart,
            ) { BasicText(text, style = TextStyle(fontFamily = QFonts.sans, fontSize = 14.sp, lineHeight = 20.sp, color = c.hint)) }
        }
        if (r.hits.size > EXCERPTS) Txt("${r.hits.size - EXCERPTS} more", SMALL, c.hint, Modifier.padding(horizontal = 12.dp, vertical = 6.dp))
    }
}
