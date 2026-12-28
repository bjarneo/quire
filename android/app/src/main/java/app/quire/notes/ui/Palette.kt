package app.quire.notes.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import app.quire.notes.state.QuireViewModel

/** The notes or the commands in a list, with a field that finds one. It takes the whole screen. */
@Composable
fun PaletteScreen(vm: QuireViewModel) {
    val c = LocalQ.current
    val p = vm.palette ?: return
    val d = vm.palData() ?: return
    val commands = d.mode == "commands"
    val fr = remember { FocusRequester() }
    val list = rememberLazyListState()
    BackHandler { vm.closePalette() }
    LaunchedEffect(Unit) {
        try {
            fr.requestFocus()
        } catch (e: IllegalStateException) {
            // Not attached yet.
        }
    }
    LaunchedEffect(d.idx) {
        val vis = list.layoutInfo.visibleItemsInfo
        if (vis.isNotEmpty() && (d.idx < vis.first().index || d.idx > vis.last().index)) list.scrollToItem(d.idx)
    }
    Column(Modifier.fillMaxSize().background(c.bg).windowInsetsPadding(WindowInsets.safeDrawing)) {
        Row(Modifier.fillMaxWidth().height(BAR).padding(start = 20.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            BasicTextField(
                value = p.q,
                onValueChange = { vm.setPaletteQuery(it) },
                singleLine = true,
                textStyle = TextStyle(fontFamily = QFonts.sans, fontSize = TITLE, color = c.ink),
                cursorBrush = SolidColor(c.acc),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go, autoCorrectEnabled = false),
                keyboardActions = KeyboardActions(onGo = { vm.runPaletteItem() }),
                modifier = Modifier.weight(1f).semantics { contentDescription = if (commands) "Run a command" else "Open a note" }.focusRequester(fr),
                decorationBox = { inner ->
                    Box(Modifier.height(TOUCH), contentAlignment = Alignment.CenterStart) {
                        if (p.q.isEmpty()) Txt(if (commands) "Run a command" else "Open a note", TITLE, c.mute, maxLines = 1)
                        inner()
                    }
                },
            )
            IconBtn(QIcons.CLOSE, "Close") { vm.closePalette() }
        }
        LazyColumn(state = list, modifier = Modifier.weight(1f).fillMaxWidth().fadeEnds(list, c.bg), contentPadding = PaddingValues(horizontal = 8.dp)) {
            itemsIndexed(d.items) { i, it ->
                val label = buildAnnotatedString {
                    it.segs.forEach { g -> if (g.hit) withStyle(SpanStyle(fontWeight = FontWeight.W600)) { append(g.t) } else append(g.t) }
                }
                Row(
                    Modifier
                        .fillMaxWidth()
                        .height(TOUCH)
                        .background(if (i == d.idx) c.act else Color.Transparent, ROUND)
                        .tap(ROUND, onClick = it.run)
                        .padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    BasicText(
                        label,
                        Modifier.weight(1f),
                        style = TextStyle(fontFamily = QFonts.sans, fontSize = BODY, color = c.ink),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (it.sub.isNotEmpty()) Txt(it.sub, SMALL, c.hint, Modifier.widthIn(max = 140.dp), maxLines = 1)
                }
            }
            if (d.items.isEmpty()) item { Quiet(if (commands) "No command has this name" else "No notes yet") }
        }
    }
}
