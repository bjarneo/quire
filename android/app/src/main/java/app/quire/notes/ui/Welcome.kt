package app.quire.notes.ui

import android.content.Intent
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.quire.notes.data.VaultRef
import app.quire.notes.state.QuireViewModel

/** The start: the folders of the last time, and the two ways to another one. */
@Composable
fun WelcomeScreen(vm: QuireViewModel) {
    val c = LocalQ.current
    val ctx = LocalContext.current
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            try {
                ctx.contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
            } catch (e: SecurityException) {
                // Some providers grant access for this session only. The folder still opens.
            }
            vm.openTree(uri)
        }
    }
    BackHandler(enabled = vm.creating != null) { vm.creating = null }
    BoxWithConstraints(Modifier.fillMaxSize().background(c.bg).windowInsetsPadding(WindowInsets.safeDrawing)) {
        val minH = maxHeight
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).heightIn(min = minH).padding(horizontal = 12.dp, vertical = 32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            // The words of a row stand 12 dp inside its fill, in line with the words over it.
            Column(Modifier.widthIn(max = 400.dp).fillMaxWidth()) {
                Lockup(Modifier.padding(horizontal = 12.dp))
                Txt("A plain editor for folders of Markdown files.", BODY, c.mute, Modifier.padding(start = 12.dp, end = 12.dp, top = 12.dp, bottom = 32.dp), lineHeight = 22.sp)
                vm.vaults.forEach { FolderLine(vm, it) }
                val creating = vm.creating
                if (creating == null) {
                    Row(Modifier.padding(start = 12.dp, end = 12.dp, top = if (vm.vaults.isEmpty()) 0.dp else 24.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        PrimaryButton("Open a folder…") { pick.launch(null) }
                        QuietButton("New folder…") { vm.creating = "" }
                    }
                } else {
                    NewFolder(vm, creating)
                }
            }
        }
    }
}

/** The name of a new folder, in the place of the two buttons. */
@Composable
private fun NewFolder(vm: QuireViewModel, name: String) {
    val fr = remember { FocusRequester() }
    LaunchedEffect(Unit) {
        try {
            fr.requestFocus()
        } catch (e: IllegalStateException) {
            // Not attached yet.
        }
    }
    Column(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 24.dp)) {
        Field(
            name, "Folder name", "Folder name", Modifier.fillMaxWidth(), focus = fr,
            keyboard = KeyboardOptions(imeAction = ImeAction.Done, autoCorrectEnabled = false),
            actions = KeyboardActions(onDone = { vm.createVault() }),
        ) { vm.creating = it }
        Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
            QuietButton("Cancel") { vm.creating = null }
            PrimaryButton("Create") { vm.createVault() }
        }
    }
}

/** A folder of the last time: its name, its path and its number of notes. A long-press opens its menu. */
@Composable
private fun FolderLine(vm: QuireViewModel, v: VaultRef) {
    val c = LocalQ.current
    var menu by remember { mutableStateOf(false) }
    Box {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 60.dp)
                .tap(ROUND, longLabel = "Show the menu", onLongClick = { menu = true }) { vm.openVault(v) }
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Txt(v.name, BODY, c.ink, weight = FontWeight.W500, maxLines = 1)
                Txt(vm.shortPath(v), SMALL, c.mute, Modifier.padding(top = 2.dp), maxLines = 1)
            }
            Txt("${num(v.count)} ${if (v.count == 1) "note" else "notes"}", SMALL, c.mute, Modifier.padding(start = 12.dp), maxLines = 1)
        }
        if (menu) {
            Menu({ menu = false }, width = 260.dp) {
                if (vm.onlyInList(v)) {
                    MenuText("These notes are only in Quire, so the folder stays in this list.", c.ink, BODY)
                } else {
                    MenuItem("Remove from this list") {
                        menu = false
                        vm.forgetVault(v)
                    }
                }
            }
        }
    }
}

/**
 * The mark from assets/brand: three 46 by 60 sheets with 6-unit corners in a 100-unit box.
 * The dark theme uses the colours of mark-on-ink.svg.
 */
@Composable
fun QuireMark(size: Dp, dark: Boolean, modifier: Modifier = Modifier) {
    val colors = if (dark) listOf(Color(0xFF3A352E), Color(0xFF5F584E), Color(0xFFB597E8))
    else listOf(Color(0xFFE1DBCF), Color(0xFFC9BFAE), Color(0xFF7A4FBA))
    Canvas(modifier.size(size)) {
        val u = this.size.width / 100f
        listOf(38f to 10f, 27f to 20f, 16f to 30f).forEachIndexed { i, (x, y) ->
            drawRoundRect(colors[i], Offset(x * u, y * u), Size(46 * u, 60 * u), CornerRadius(6 * u, 6 * u))
        }
    }
}

/** The mark and the name of the app. */
@Composable
private fun Lockup(modifier: Modifier = Modifier) {
    val c = LocalQ.current
    Row(modifier.semantics(mergeDescendants = true) { contentDescription = "Quire" }, verticalAlignment = Alignment.CenterVertically) {
        // The mark stands in from the edge of its box by 16 of 100, so its front sheet lines up with the text.
        QuireMark(40.dp, c.dark, Modifier.offset(x = (-6.4).dp))
        BasicText(
            "quire",
            style = TextStyle(fontFamily = QFonts.sans, fontWeight = FontWeight.W600, fontSize = 34.sp, letterSpacing = (-0.04).em, color = c.ink),
        )
    }
}
