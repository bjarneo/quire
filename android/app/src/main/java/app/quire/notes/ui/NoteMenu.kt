package app.quire.notes.ui

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import app.quire.notes.core.Md
import app.quire.notes.state.Mode
import app.quire.notes.state.QuireViewModel
import kotlin.math.max
import kotlin.math.roundToInt

/** What opened the menu of a note: the button at the top, the name of an open note, its row in the tree, or its text. */
internal enum class MenuFrom { Bar, Name, Tree, Text }

private enum class Step { Actions, Move, Delete }

/**
 * The menu of a note. The button at the top opens it for the note on screen, with the outline,
 * focus mode and the number of words. A long-press on the name, on the row in the tree or on the
 * preview opens it too, and so does "Note actions…" in the text selection menu. A line that does
 * not apply to the note stays out. [at] puts the menu at a point.
 */
@Composable
internal fun NoteMenu(vm: QuireViewModel, path: String, from: MenuFrom, at: IntOffset? = null, onDismiss: () -> Unit) {
    var step by remember(path) { mutableStateOf(Step.Actions) }
    Menu(onDismiss, right = from == MenuFrom.Bar, at = at) {
        when (step) {
            Step.Move -> FolderPick(vm, Md.dir(path)) { dir ->
                onDismiss()
                vm.moveNote(path, dir)
            }
            Step.Delete -> DeleteQuestion("Move ${Md.base(path)} to the trash?", onDismiss) { vm.deleteNote(path) }
            Step.Actions -> Actions(vm, path, from, onDismiss) { step = it }
        }
    }
}

@Composable
private fun Actions(vm: QuireViewModel, path: String, from: MenuFrom, onDismiss: () -> Unit, go: (Step) -> Unit) {
    val c = LocalQ.current
    @Composable
    fun item(label: String, run: () -> Unit) = MenuItem(label) {
        onDismiss()
        run()
    }
    val locked = vm.noteLocked(path)
    if (from == MenuFrom.Bar && !locked) {
        item("Show outline") { vm.outlineOpen = true }
        item("Focus mode") { vm.toggleFocus() }
        MenuLine()
    }
    item("Rename") { vm.renameNote(path) }
    item(if (vm.isPinned(path)) "Unpin" else "Pin") { vm.togglePin(path) }
    MenuItem("Move to…") { go(Step.Move) }
    // A locked note shares only while it is unlocked.
    if (!locked) item("Share") { vm.shareNote(path) }
    if (path in vm.unlocked) {
        item("Lock now") { vm.lockNow(path) }
        item("Remove password") { vm.removePasswordOf(path) }
    } else if (!locked) {
        item("Lock with a password…") { vm.lockNoteAsk(path) }
    }
    if (from == MenuFrom.Bar || from == MenuFrom.Name) item("Close") { vm.closeTab(path) }
    if (from == MenuFrom.Name && vm.tabs.size > 1) item("Close the others") { vm.closeOtherTabs(path) }
    MenuLine()
    MenuItem("Delete note", color = c.err) { go(Step.Delete) }
    if (from != MenuFrom.Bar) return

    // The state of the note at the end: its words, the time to read it, and the last sync.
    val sync = vm.syncLabel()
    val about = listOfNotNull(if (locked) null else words(vm), sync?.first?.takeUnless { sync.third })
    if (about.isEmpty() && sync == null) return
    MenuLine()
    if (sync?.third == true) MenuItem(sync.first, color = c.err) { onDismiss(); vm.openSyncSettings() }
    if (about.isNotEmpty()) MenuText(about.joinToString("\n"))
}

/** "262 words · 1 min read", or "12 of 262 words" with a selection. */
private fun words(vm: QuireViewModel): String {
    val doc = vm.editor.text
    val all = Md.words(doc)
    val sel = vm.editor.selection
    if (vm.mode == Mode.Source && !sel.collapsed) return "${num(Md.words(doc.substring(sel.min, minOf(sel.max, doc.length))))} of ${count(all)}"
    return if (all == 0) count(all) else "${count(all)} · ${max(1, (all / 230f).roundToInt())} min read"
}

/** The folders in a menu, with a tick at [here]. A folder in a folder stands further in. */
@Composable
internal fun FolderPick(vm: QuireViewModel, here: String, onPick: (String) -> Unit) {
    MenuItem("Folder root", on = here.isEmpty()) { onPick("") }
    vm.folderList().forEach { f ->
        MenuItem(f.substringAfterLast('/'), on = f == here, inset = (f.count { it == '/' } * 16).dp) { onPick(f) }
    }
}

/** A delete asks first. The file goes to .trash. */
@Composable
internal fun DeleteQuestion(question: String, onDismiss: () -> Unit, onDelete: () -> Unit) {
    val c = LocalQ.current
    MenuText(question, c.ink, BODY)
    Row {
        MenuItem("Cancel", Modifier.weight(1f)) { onDismiss() }
        MenuItem("Delete", Modifier.weight(1f), color = c.err) {
            onDismiss()
            onDelete()
        }
    }
}

/**
 * Calls [onLongPress] with the press point after a long-press that does not move. The detector
 * only watches the events, so taps on links, tags, task boxes and images still work, and a
 * scroll or a fling never opens the menu. After a long-press, it takes the rest of the gesture,
 * so the release taps nothing.
 */
internal fun Modifier.longPressAt(onLongPress: (Offset) -> Unit): Modifier = pointerInput(Unit) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        val slop = viewConfiguration.touchSlop
        // A release, a second finger or a move ends the wait. Null means the press held on.
        var ended = false
        val waited = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
            while (!ended) {
                val ev = awaitPointerEvent(PointerEventPass.Initial)
                val ch = ev.changes.firstOrNull { it.id == down.id }
                if (ch == null || !ch.pressed || ev.changes.size > 1 || (ch.position - down.position).getDistance() > slop) ended = true
            }
        }
        if (waited == null && !ended) {
            onLongPress(down.position)
            while (true) {
                val ev = awaitPointerEvent(PointerEventPass.Initial)
                ev.changes.forEach { it.consume() }
                if (ev.changes.none { it.pressed }) break
            }
        }
    }
}
