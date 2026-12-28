package app.quire.notes.ui

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.quire.notes.core.BCode
import app.quire.notes.core.BHead
import app.quire.notes.core.BHr
import app.quire.notes.core.BImage
import app.quire.notes.core.BList
import app.quire.notes.core.BPara
import app.quire.notes.core.BQuote
import app.quire.notes.core.BTable
import app.quire.notes.core.Block
import app.quire.notes.core.LItem
import app.quire.notes.core.Md
import app.quire.notes.core.TAlign
import app.quire.notes.state.QuireViewModel
import kotlin.math.max
import kotlin.math.min

/** Text with decorations drawn behind it. */
@Composable
fun RichText(rich: Rich, style: TextStyle, modifier: Modifier = Modifier) {
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    val d = LocalDensity.current
    val basePx = with(d) { if (style.fontSize == TextUnit.Unspecified) 16.sp.toPx() else style.fontSize.toPx() }
    BasicText(
        text = rich.text,
        modifier = modifier.drawBehind { layout?.let { drawDecos(it, rich.decos, basePx) } },
        style = style,
        onTextLayout = { layout = it },
    )
}

/** The note as a page to read. */
@Composable
fun PreviewPane(vm: QuireViewModel, screenH: Dp) {
    val c = LocalQ.current
    val set = vm.settings
    val ctx = LocalContext.current
    val density = LocalDensity.current
    // An unlocked note gives its plain text. The folder copy stays sealed.
    val text = vm.activeText()
    val blocks = remember(text) { Md.parseBlocks(text) }
    val serif = set.previewFont == "serif"
    val rootSize = set.size + if (serif) 3 else 1
    val mono = QFonts.editor(set.font)
    val names = vm.names
    val scroll = rememberScrollState()
    val positions = remember { mutableStateMapOf<Int, Float>() }
    val act = remember(vm) {
        object : PreviewActions {
            override fun openLink(target: String) = vm.openLink(target)
            override fun searchTag(tag: String) = vm.searchTag(tag)
            override fun openUrl(url: String) {
                try {
                    ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                } catch (e: ActivityNotFoundException) {
                    vm.flash("No app can open $url.")
                } catch (e: Exception) {
                    vm.flash("Quire cannot open $url.")
                }
            }
        }
    }
    val root = TextStyle(
        fontFamily = if (serif) QFonts.serifText else QFonts.sans,
        fontSize = rootSize.sp,
        lineHeight = (if (serif) 1.62f else 1.65f).em,
        color = c.ink,
        lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
    )
    val rPx = with(density) { rootSize.sp.toDp() }
    fun em(x: Float): Dp = rPx * x

    // Scroll to a heading from the outline.
    val req = vm.scrollReq
    LaunchedEffect(req) {
        val q = req ?: return@LaunchedEffect
        withFrameNanos { }
        val y = positions[q.line]
        if (y != null) scroll.animateScrollTo(max(0, (y - with(density) { 32.dp.toPx() }).toInt()))
        vm.scrollReq = null
    }
    // Track the heading at the top for the outline.
    LaunchedEffect(blocks) {
        snapshotFlow { scroll.value }.collect { v ->
            val top = v + with(density) { 100.dp.toPx() }
            var cur = 0
            blocks.forEach { b -> if (b is BHead && (positions[b.line] ?: Float.MAX_VALUE) <= top) cur = b.index }
            if (cur != vm.prevHead) vm.prevHead = cur
        }
    }

    // A long-press anywhere on the note opens the note menu at the press point.
    var actionsAt by remember { mutableStateOf<IntOffset?>(null) }
    val haptics = LocalHapticFeedback.current
    BoxWithConstraints(
        Modifier.fillMaxSize().then(if (vm.focus) Modifier else Modifier.fadeEnds(scroll, c.bg)).longPressAt { p ->
            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
            actionsAt = IntOffset(p.x.toInt(), p.y.toInt())
        }
    ) {
        val side = sidePad(maxWidth, vm.focus)
        val colMax = columnMax(vm)
        Column(Modifier.fillMaxSize().verticalScroll(scroll), horizontalAlignment = Alignment.CenterHorizontally) {
            Column(
                Modifier
                    .widthIn(max = if (colMax == Dp.Unspecified) Dp.Infinity else colMax + side * 2)
                    .fillMaxWidth()
                    .padding(
                        start = side, end = side,
                        top = if (vm.focus) screenH * 0.16f else TOP_PAD,
                        bottom = screenH * (if (vm.focus) 0.48f else 0.38f),
                    )
            ) {
                var prevBottom = 0.dp
                blocks.forEachIndexed { i, b ->
                    val (mt, mb) = margins(b)
                    // The first block starts at the top of the column, as the first line of the source does.
                    val gap = if (i == 0) 0.dp else max(prevBottom.value, em(mt).value).dp
                    Spacer(Modifier.height(gap))
                    Box(Modifier.fillMaxWidth().onGloballyPositioned { positions[b.line] = it.positionInParent().y }) {
                        BlockView(b, root, serif, mono, c, names, act, vm, ::em)
                    }
                    prevBottom = em(mb)
                }
                Spacer(Modifier.height(prevBottom))
            }
        }
        val a = vm.active
        val at = actionsAt
        if (a != null && at != null) NoteMenu(vm, a, MenuFrom.Text, at = at) { actionsAt = null }
    }
}

/** Top and bottom margins in root em, with the element font size already applied. */
private fun margins(b: Block): Pair<Float, Float> = when (b) {
    is BHead -> when (b.level) {
        1 -> 0f to 0.7f * 1.72f
        2 -> 1.7f * 1.3f to 0.55f * 1.3f
        else -> 1.5f * 1.08f to 0.45f * 1.08f
    }
    is BPara -> 0f to 0.95f
    is BQuote -> 1.3f to 1.3f
    is BCode -> 1.2f * 0.74f to 1.3f * 0.74f
    is BHr -> 2.2f to 2.2f
    is BList -> 0.25f to 1f
    is BImage -> 0.4f to 0.95f
    is BTable -> 1.2f to 1.3f
}

@Composable
private fun BlockView(
    b: Block,
    root: TextStyle,
    serif: Boolean,
    mono: androidx.compose.ui.text.font.FontFamily,
    c: QColors,
    names: Map<String, String>,
    act: PreviewActions,
    vm: QuireViewModel,
    em: (Float) -> Dp,
) {
    fun rich(s: String) = Inline.build(s, c, names, mono, act)
    when (b) {
        is BHead -> {
            val (size, lh, w) = when (b.level) {
                1 -> Triple(1.72f, 1.15f, if (serif) FontWeight.W500 else FontWeight.W600)
                2 -> Triple(1.3f, 1.25f, FontWeight.W600)
                else -> Triple(1.08f, 1.3f, FontWeight.W600)
            }
            val st = root.copy(
                fontFamily = if (serif) (if (b.level <= 2) QFonts.serifHead else QFonts.serifText) else QFonts.sans,
                fontSize = root.fontSize * size,
                lineHeight = lh.em,
                fontWeight = w,
                letterSpacing = if (b.level == 1) (-0.012f).em else TextUnit.Unspecified,
            )
            RichText(remember(b, c, names) { rich(b.text) }, st)
        }
        is BPara -> RichText(remember(b, c, names) { rich(b.text) }, root)
        is BQuote -> Row(Modifier.height(IntrinsicSize.Min)) {
            Box(Modifier.width(2.dp).fillMaxHeight().background(c.mark))
            Box(Modifier.padding(start = em(1.1f), top = em(0.1f), bottom = em(0.1f))) {
                RichText(remember(b, c, names) { rich(b.text) }, root.copy(color = c.ink2, fontStyle = FontStyle.Italic))
            }
        }
        is BCode -> Box(
            Modifier
                .fillMaxWidth()
                .background(c.code, RoundedCornerShape(8.dp))
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 18.dp, vertical = 14.dp)
        ) {
            BasicText(
                b.code,
                style = TextStyle(
                    fontFamily = mono, fontSize = root.fontSize * 0.74f, lineHeight = 1.65.em, color = c.ink2,
                    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
                ),
                softWrap = false,
            )
        }
        is BHr -> Box(Modifier.fillMaxWidth().height(1.dp).background(c.line))
        is BImage -> Column(verticalArrangement = Arrangement.spacedBy(em(0.6f))) {
            b.images.forEach { img -> Picture(vm, img, c, root.fontSize, em) }
        }
        is BList -> {
            // Every level has one column for its markers, as wide as its widest number. So the
            // texts of bullets, tasks and numbers line up.
            val m = rememberTextMeasurer()
            val d = LocalDensity.current
            val columns = remember(b, root, d) {
                val widths = HashMap<Int, Dp>()
                for (item in b.items) {
                    val w = if (item.numbered) with(d) { m.measure(item.mk, numberStyle(root)).size.width.toDp() } else 0.dp
                    widths[item.level] = maxOf(widths[item.level] ?: em(1f), w)
                }
                widths
            }
            Column(verticalArrangement = Arrangement.spacedBy(em(0.25f))) {
                b.items.forEach { item -> ListRow(item, columns.getValue(item.level), root, c, vm, em) { s -> remember(s, c, names) { rich(s) } } }
            }
        }
        is BTable -> TableView(b, root, c, em, remember(b, c, names) { (listOf(b.head) + b.rows).map { r -> r.map { rich(it) } } })
    }
}

/**
 * The widths of a table's columns: the widest content of each one when all of it fits. Otherwise
 * the widest columns give up room first, so a short value, such as a date, stays on one line. A
 * column is never narrower than its longest word. The desktop app has the same rule.
 */
internal fun columnWidths(natural: IntArray, fit: IntArray, avail: Int): IntArray {
    fun at(cap: Int) = IntArray(natural.size) { max(fit[it], min(natural[it], cap)) }
    var low = 0
    var high = natural.maxOrNull() ?: 0
    if (at(high).sum() <= avail) return at(high)
    while (high - low > 1) {
        val cap = (low + high) / 2
        if (at(cap).sum() <= avail) low = cap else high = cap
    }
    return at(low)
}

/**
 * A table: a rule under the header and between the rows, and no lines between the columns. A table
 * whose words are wider than the text scrolls sideways, with a fade at an edge that hides columns.
 * Follows table() in desktop/src/ui/preview.rs.
 * [cells] holds the header row first, then the body rows.
 */
@Composable
private fun TableView(b: BTable, root: TextStyle, c: QColors, em: (Float) -> Dp, cells: List<List<Rich>>) {
    val n = b.align.size
    val body = root.copy(fontSize = root.fontSize * 0.9f, lineHeight = 1.5.em, fontFeatureSettings = "tnum")
    val bold = body.copy(fontWeight = FontWeight.W600)
    val padX = em(0.75f)
    val padY = em(0.45f)
    // A rule under the header, and one between each two body rows.
    val ruleCount = max(1, b.rows.size)
    val scroll = rememberScrollState()
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val avail = constraints.maxWidth
        val fade = Modifier
            .graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen)
            .drawWithContent {
                drawContent()
                val w = 32.dp.toPx()
                if (scroll.canScrollForward) {
                    drawRect(Brush.horizontalGradient(listOf(Color.Black, Color.Transparent), startX = size.width - w, endX = size.width), blendMode = BlendMode.DstIn)
                }
                if (scroll.canScrollBackward) {
                    drawRect(Brush.horizontalGradient(listOf(Color.Transparent, Color.Black), startX = 0f, endX = w), blendMode = BlendMode.DstIn)
                }
            }
        Box(Modifier.fillMaxWidth().then(fade).horizontalScroll(scroll)) {
            Layout(content = {
                cells.forEachIndexed { r, row ->
                    row.forEachIndexed { j, rich ->
                        val align = when (b.align[j]) {
                            TAlign.LEFT -> TextAlign.Start
                            TAlign.CENTER -> TextAlign.Center
                            TAlign.RIGHT -> TextAlign.End
                        }
                        // The first and last columns line up with the text above and below the table.
                        val pad = Modifier.padding(start = if (j == 0) 0.dp else padX, end = if (j == n - 1) 0.dp else padX, top = padY, bottom = padY)
                        RichText(rich, (if (r == 0) bold else body).copy(textAlign = align), pad)
                    }
                }
                repeat(ruleCount) { k -> Box(Modifier.background(if (k == 0) c.mark else c.line)) }
            }) { ms, _ ->
                val cellCount = cells.size * n
                val natural = IntArray(n)
                val fit = IntArray(n)
                for (k in 0 until cellCount) {
                    val j = k % n
                    natural[j] = max(natural[j], ms[k].maxIntrinsicWidth(Constraints.Infinity))
                    fit[j] = max(fit[j], ms[k].minIntrinsicWidth(Constraints.Infinity))
                }
                val widths = columnWidths(natural, fit, avail)
                val total = widths.sum()
                val placed = (0 until cellCount).map { k -> ms[k].measure(Constraints.fixedWidth(widths[k % n])) }
                val rowH = IntArray(cells.size) { r -> (0 until n).maxOf { placed[r * n + it].height } }
                val rulePx = max(1, 1.dp.roundToPx())
                val rules = (cellCount until ms.size).map { ms[it].measure(Constraints.fixed(total, rulePx)) }
                layout(total, rowH.sum() + rules.size * rulePx) {
                    var y = 0
                    rowH.forEachIndexed { r, h ->
                        var x = 0
                        for (j in 0 until n) {
                            placed[r * n + j].placeRelative(x, y)
                            x += widths[j]
                        }
                        y += h
                        if (r < rules.size) {
                            rules[r].placeRelative(0, y)
                            y += rulePx
                        }
                    }
                }
            }
        }
    }
}

/** The tick of a task that is done. */
private val TICK = Glyph(QIcons.CHECK.d, 2.6f)

private val LItem.numbered get() = !task && mk.any { it.isDigit() }

/** The figures of a numbered list have one width, so the numbers line up. */
private fun numberStyle(root: TextStyle) = root.copy(fontFeatureSettings = "tnum")

/** One list item: its marker in a [column] that the whole level shares, and its text. */
@Composable
private fun ListRow(
    item: LItem,
    column: Dp,
    root: TextStyle,
    c: QColors,
    vm: QuireViewModel,
    em: (Float) -> Dp,
    rich: @Composable (String) -> Rich,
) {
    val density = LocalDensity.current
    Row(Modifier.padding(start = em(item.level * 1.5f))) {
        when {
            item.task -> {
                val tenth = with(density) { em(0.1f).roundToPx() }
                val vpad = 4.dp
                val box = em(0.85f)
                Box(
                    Modifier
                        .alignBy { m -> m.measuredHeight - tenth - with(density) { vpad.roundToPx() } }
                        .tap(onClick = { vm.toggleTask(item.line) }, pressed = Color.Transparent)
                        .padding(top = vpad, bottom = vpad, end = em(0.65f) + column - box)
                ) {
                    Box(
                        Modifier
                            .size(box)
                            .then(
                                if (item.done) Modifier.background(c.button, RoundedCornerShape(3.dp))
                                else Modifier.border(1.5.dp, c.mark, RoundedCornerShape(3.dp))
                            ),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (item.done) QIcon(TICK, box * 0.72f, c.onAcc)
                    }
                }
            }
            item.numbered -> Box(Modifier.alignByBaseline().padding(end = em(0.65f))) {
                BasicText(item.mk, Modifier.width(column), style = numberStyle(root).copy(color = c.mute, textAlign = TextAlign.End), softWrap = false)
            }
            else -> Box(Modifier.alignByBaseline().padding(end = em(0.65f))) {
                BasicText("•", Modifier.width(column), style = root.copy(color = c.mute, textAlign = TextAlign.Center))
            }
        }
        val st = if (item.done) root.copy(color = c.mute, textDecoration = androidx.compose.ui.text.style.TextDecoration.LineThrough) else root
        RichText(rich(item.text), st, Modifier.weight(1f).alignByBaseline())
    }
}
