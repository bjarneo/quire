package app.quire.notes.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import kotlin.math.max
import kotlin.math.min

/** An icon: strokes in a box of 16 units, [stroke] units wide. */
class Glyph(val d: String, val stroke: Float = 1.3f)

/** The icons. The desktop app has the same ones. */
object QIcons {
    val SIDEBAR = Glyph("M4 3h8a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM6 3v10")
    val PLUS = Glyph("M8 3v10M3 8h10")
    val MINUS = Glyph("M3 8h10")
    val CLOSE = Glyph("M4.2 4.2l7.6 7.6M11.8 4.2l-7.6 7.6")
    val DOWN = Glyph("M4.5 6.25l3.5 3.5 3.5-3.5", 1.5f)
    val RIGHT = Glyph("M6.25 4.5l3.5 3.5-3.5 3.5", 1.5f)
    val SEARCH = Glyph("M2.5 7a4.5 4.5 0 1 0 9 0a4.5 4.5 0 1 0-9 0M10.5 10.5L14 14", 1.4f)
    val CHECK = Glyph("M3.2 8.4l3.2 3.2 6.4-7", 1.6f)
    /** A menu with more. */
    val MORE = Glyph("M3.4 8h.01M8 8h.01M12.6 8h.01", 2.4f)
    /** To the preview. */
    val EYE = Glyph("M1.5 8s2.4-4.5 6.5-4.5S14.5 8 14.5 8s-2.4 4.5-6.5 4.5S1.5 8 1.5 8zM6 8a2 2 0 1 0 4 0a2 2 0 1 0-4 0")
    /** Back to the source. */
    val PENCIL = Glyph("M2.9 13.1l.8-3.2 6.9-6.9a1.45 1.45 0 0 1 2.05 0l.35.35a1.45 1.45 0 0 1 0 2.05l-6.9 6.9zM9.3 4.3l2.4 2.4")
    val BOLD = Glyph("M4.8 2.8h3.9a2.6 2.6 0 0 1 0 5.2H4.8zM4.8 8h4.6a2.6 2.6 0 0 1 0 5.2H4.8z", 1.6f)
    val ITALIC = Glyph("M7 2.8h5.2M3.8 13.2H9M9.6 2.8L6.4 13.2")
    val HEADING = Glyph("M4 3v10M12 3v10M4 8h8", 1.4f)
    val LINK = Glyph("M6.9 9.1a2.6 2.6 0 0 0 3.7 0l2.1-2.1a2.6 2.6 0 0 0-3.7-3.7l-.7.7M9.1 6.9a2.6 2.6 0 0 0-3.7 0L3.3 9a2.6 2.6 0 0 0 3.7 3.7l.7-.7")
    val BULLETS = Glyph("M2.85 4a.35.35 0 1 0 .7 0a.35.35 0 1 0-.7 0M2.85 8a.35.35 0 1 0 .7 0a.35.35 0 1 0-.7 0M2.85 12a.35.35 0 1 0 .7 0a.35.35 0 1 0-.7 0M6.2 4h7.6M6.2 8h7.6M6.2 12h7.6")
    val TASK = Glyph("M5 2.6h6a2.4 2.4 0 0 1 2.4 2.4v6a2.4 2.4 0 0 1-2.4 2.4H5a2.4 2.4 0 0 1-2.4-2.4V5A2.4 2.4 0 0 1 5 2.6zM5.3 8.2l1.9 1.9 3.6-4")
    /** A picture with a hill and a sun: insert an image. */
    val IMAGE = Glyph("M4 3h8a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM9.3 6.2a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0M2.6 11.6l3.6-3.7 2.6 2.6 1.6-1.5 3 2.8")
    /** A microphone: dictation. */
    val MIC = Glyph("M8 1.75a2.25 2.25 0 0 1 2.25 2.25v3.5a2.25 2.25 0 0 1-4.5 0V4A2.25 2.25 0 0 1 8 1.75zM3.25 7.5a4.75 4.75 0 0 0 9.5 0M8 12.25v2")
}

@Composable
fun QIcon(g: Glyph, size: Dp, color: Color, modifier: Modifier = Modifier) {
    val path = remember(g) { PathParser().parsePathString(g.d).toPath() }
    Canvas(modifier.size(size)) {
        val s = this.size.width / 16f
        scale(s, s, pivot = Offset.Zero) {
            drawPath(path, color, style = Stroke(width = g.stroke, cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
    }
}

/** A press target. A fill shows the press, and there is no ripple. */
@Composable
fun Modifier.tap(
    shape: Shape = RectangleShape,
    pressed: Color = LocalQ.current.act,
    enabled: Boolean = true,
    role: Role = Role.Button,
    longLabel: String? = null,
    onLongClick: (() -> Unit)? = null,
    onClick: () -> Unit,
): Modifier {
    val src = remember { MutableInteractionSource() }
    val isPressed by src.collectIsPressedAsState()
    return this
        .clip(shape)
        .background(if (isPressed) pressed else Color.Transparent)
        .combinedClickable(
            interactionSource = src, indication = null, enabled = enabled, role = role,
            onLongClickLabel = longLabel, onLongClick = onLongClick, onClick = onClick,
        )
}

@Composable
fun Txt(
    text: String,
    size: TextUnit,
    color: Color,
    modifier: Modifier = Modifier,
    weight: FontWeight = FontWeight.W400,
    family: FontFamily = QFonts.sans,
    lineHeight: TextUnit = TextUnit.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    centred: Boolean = false,
) {
    BasicText(
        text = text,
        modifier = modifier,
        style = TextStyle(
            color = color, fontSize = size, fontWeight = weight, fontFamily = family, lineHeight = lineHeight,
            textAlign = if (centred) TextAlign.Center else TextAlign.Unspecified,
            // Centred lines have about the same length.
            lineBreak = if (centred) LineBreak.Heading else LineBreak.Unspecified,
        ),
        maxLines = maxLines,
        overflow = if (maxLines == Int.MAX_VALUE) TextOverflow.Clip else TextOverflow.Ellipsis,
    )
}

/** A line of quiet text in a list, such as "No matches". */
@Composable
fun Quiet(text: String, modifier: Modifier = Modifier) {
    Txt(text, BODY, LocalQ.current.hint, modifier.padding(horizontal = 12.dp, vertical = 12.dp), lineHeight = 22.sp)
}

/** [tap] for one of the values of a setting. [fill] is its fill while no press holds it. */
@Composable
fun Modifier.pick(on: Boolean, shape: Shape = ROUND, fill: Color = Color.Transparent, enabled: Boolean = true, onClick: () -> Unit): Modifier {
    val src = remember { MutableInteractionSource() }
    val isPressed by src.collectIsPressedAsState()
    return this
        .clip(shape)
        .background(if (isPressed) LocalQ.current.act else fill)
        .selectable(on, interactionSource = src, indication = null, enabled = enabled, role = Role.RadioButton, onClick = onClick)
}

/** The least size of a press target, and the height of a line of a list or a menu. */
val TOUCH = 48.dp

/** The height of a button with words, a field and a switch of values. */
val CONTROL = 44.dp

/** The corners of a line of a list, a button and a field. */
val ROUND = RoundedCornerShape(10.dp)

/**
 * An icon button. It takes a touch on the whole of its box, and shows the press on 40 dp of it.
 * [label] is what TalkBack says. [dot] puts a small dot on the icon.
 */
@Composable
fun IconBtn(
    glyph: Glyph,
    label: String,
    modifier: Modifier = Modifier,
    size: Dp = 20.dp,
    color: Color = LocalQ.current.mute,
    dot: Color? = null,
    onClick: () -> Unit,
) {
    val src = remember { MutableInteractionSource() }
    val pressed by src.collectIsPressedAsState()
    Box(
        modifier
            .size(TOUCH)
            .clickable(interactionSource = src, indication = null, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.size(40.dp).background(if (pressed) LocalQ.current.act else Color.Transparent, ROUND), contentAlignment = Alignment.Center) {
            QIcon(glyph, size, color)
            if (dot != null) Box(Modifier.offset(9.dp, (-7).dp).size(7.dp).background(dot, CircleShape))
        }
    }
}

/**
 * A surface that floats over the screen: its shadow, the raised fill and a hairline. A popup
 * window cuts the shadow off 16 dp from the surface, and the shadow is longest near the bottom of
 * the screen. So a higher [lift] than 5 dp is only for a surface in the main window.
 */
@Composable
fun Modifier.floating(shape: Shape, lift: Dp = 5.dp): Modifier {
    val c = LocalQ.current
    return shadow(lift, shape, ambientColor = c.shade, spotColor = c.shade)
        .background(c.raised, shape)
        .border(1.dp, c.ring, shape)
}

/** The content of a list fades out at an edge that hides more of it. */
fun Modifier.fadeSides(state: ScrollableState, w: Dp = 20.dp): Modifier = this
    .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
    .drawWithContent {
        drawContent()
        val f = minOf(w.toPx(), size.width / 2)
        // A brush without a size draws black.
        if (size.isEmpty()) return@drawWithContent
        if (state.canScrollBackward) drawRect(Brush.horizontalGradient(listOf(Color.Transparent, Color.Black), 0f, f), blendMode = BlendMode.DstIn)
        if (state.canScrollForward) drawRect(Brush.horizontalGradient(listOf(Color.Black, Color.Transparent), size.width - f, size.width), blendMode = BlendMode.DstIn)
    }

/** [fadeSides] for a list that scrolls up and down, on the solid colour [page]. */
fun Modifier.fadeEnds(state: ScrollableState, page: Color, h: Dp = 24.dp): Modifier = drawWithContent {
    drawContent()
    val f = minOf(h.toPx(), size.height / 2)
    if (size.isEmpty()) return@drawWithContent
    val clear = page.copy(alpha = 0f)
    // An ease out. A straight ramp shows its end as an edge.
    val stops = arrayOf(0f to page, 0.5f to page.copy(alpha = 0.4f), 1f to clear)
    if (state.canScrollBackward) drawRect(Brush.verticalGradient(*stops, startY = 0f, endY = f), size = Size(size.width, f))
    if (state.canScrollForward) drawRect(Brush.verticalGradient(*stops, startY = size.height, endY = size.height - f), Offset(0f, size.height - f), Size(size.width, f))
}

// ---- Menus -----------------------------------------------------------------------------------

/**
 * Puts a menu under its button, at the left or the right edge of it. Without room under the
 * button, the menu goes over it. [at] is a point in the button to open at. The window is [broad]
 * with the cutout for the camera, and [tall] without the keyboard, which closes for the menu.
 */
private class MenuPlace(val right: Boolean, val at: IntOffset?, val gap: Int, val edge: Int, val broad: Int, val tall: Int) : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
        val (w, h) = popupContentSize.width to popupContentSize.height
        val end = right == (layoutDirection == LayoutDirection.Ltr)
        val x = if (at != null) anchorBounds.left + at.x else if (end) anchorBounds.right - w else anchorBounds.left
        val top = if (at != null) anchorBounds.top + at.y else anchorBounds.top
        val under = (if (at != null) top else anchorBounds.bottom) + gap
        val room = max(windowSize.height, tall)
        val y = if (under + h + edge <= room) under else top - gap - h
        return IntOffset(
            x.coerceIn(edge, max(edge, max(windowSize.width, broad) - w - edge)),
            y.coerceIn(edge, max(edge, room - h - edge)),
        )
    }
}

/**
 * A menu on the box that holds it. [takesFocus] is false for a menu that leaves the keyboard open.
 * A menu that is taller than the window scrolls.
 */
@Composable
fun Menu(
    onDismiss: () -> Unit,
    right: Boolean = false,
    at: IntOffset? = null,
    width: Dp = 232.dp,
    takesFocus: Boolean = true,
    start: Int = 0,
    content: @Composable ColumnScope.() -> Unit,
) {
    val d = LocalDensity.current
    val size = LocalWindowInfo.current.containerSize
    val window = size.height
    // Large text gets a wider menu.
    val wide = with(d) { minOf(width * fontScale.coerceIn(1f, 1.5f), size.width.toDp() - 16.dp) }
    val bars = WindowInsets.systemBars.getTop(d) + WindowInsets.systemBars.getBottom(d)
    // The keyboard closes when a menu takes the focus, so its room counts.
    val tall = if (takesFocus) window - bars else 0
    val place = remember(right, at, d, size, tall) { with(d) { MenuPlace(right, at, 4.dp.roundToPx(), 8.dp.roundToPx(), size.width, tall) } }
    val most = with(d) { (window - bars).toDp() } - 16.dp
    Popup(popupPositionProvider = place, onDismissRequest = onDismiss, properties = PopupProperties(focusable = takesFocus)) {
        // The menu grows out of the corner at its button.
        val grown = remember { Animatable(0f) }
        LaunchedEffect(Unit) { grown.animateTo(1f, tween(120, easing = LinearOutSlowInEasing)) }
        Column(
            Modifier
                .graphicsLayer {
                    val s = 0.96f + 0.04f * grown.value
                    scaleX = s
                    scaleY = s
                    alpha = grown.value
                    // An alpha on the whole layer would cut the shadow off at its edges.
                    compositingStrategy = CompositingStrategy.ModulateAlpha
                    transformOrigin = TransformOrigin(if (right) 1f else 0f, 0f)
                }
                .width(wide)
                .heightIn(max = minOf(560.dp, most))
                .floating(RoundedCornerShape(14.dp))
                .verticalScroll(rememberScrollState(start))
                .padding(6.dp),
            content = content,
        )
    }
}

/** One line of a menu. [on] is the value that is picked, in a list of values: null when the menu has no values. */
@Composable
fun MenuItem(
    label: String,
    modifier: Modifier = Modifier,
    color: Color = LocalQ.current.ink,
    family: FontFamily = QFonts.sans,
    on: Boolean? = null,
    inset: Dp = 0.dp,
    enabled: Boolean = true,
    before: (@Composable () -> Unit)? = null,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(8.dp)
    val press = if (on == null) Modifier.tap(shape, enabled = enabled, onClick = onClick) else Modifier.pick(on, shape, enabled = enabled, onClick = onClick)
    Row(
        modifier.fillMaxWidth().heightIn(min = TOUCH).then(press).padding(start = 12.dp + inset, end = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        before?.invoke()
        Txt(label, BODY, color, Modifier.weight(1f), family = family, maxLines = 1)
        if (on == true) QIcon(QIcons.CHECK, 16.dp, LocalQ.current.ink)
    }
}

/** Small text in a menu, such as a question or a count. */
@Composable
fun MenuText(text: String, color: Color = LocalQ.current.hint, size: TextUnit = SMALL) {
    Txt(text, size, color, Modifier.padding(start = 12.dp, end = 12.dp, top = 10.dp, bottom = 8.dp), lineHeight = size * 1.4f)
}

/** The line between two groups of a menu. */
@Composable
fun MenuLine() {
    Box(Modifier.padding(horizontal = 12.dp, vertical = 5.dp).fillMaxWidth().height(1.dp).background(LocalQ.current.ring))
}

// ---- Controls --------------------------------------------------------------------------------

class SegOpt(val label: String, val on: Boolean, val onClick: () -> Unit)

/** The values of a setting side by side. The one that is on has a fill and the ink colour. */
@Composable
fun Segmented(opts: List<SegOpt>, modifier: Modifier = Modifier) {
    val c = LocalQ.current
    Row(modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        opts.forEach { o ->
            Box(
                Modifier.height(CONTROL).pick(o.on, fill = if (o.on) c.act else Color.Transparent, onClick = o.onClick).padding(horizontal = SEG_PAD),
                contentAlignment = Alignment.Center,
            ) { Txt(o.label, BODY, if (o.on) c.ink else c.mute, maxLines = 1) }
        }
    }
}

/** The space between the words of a value and the edges of its fill. */
val SEG_PAD = 12.dp

/** The picture of a switch. The line around it takes the press. */
@Composable
fun Knob(on: Boolean) {
    val c = LocalQ.current
    val at by animateFloatAsState(if (on) 1f else 0f, tween(140), label = "switch")
    Box(Modifier.size(42.dp, 26.dp).background(if (on) c.button else c.mark, CircleShape)) {
        Box(Modifier.offset { IntOffset((3.dp + 16.dp * at).roundToPx(), 3.dp.roundToPx()) }.size(20.dp).shadow(1.dp, CircleShape).background(Color.White, CircleShape))
    }
}

/** The button for the main action of a page or a dialog, in the solid accent. */
@Composable
fun PrimaryButton(label: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val c = LocalQ.current
    Words(label, c.onAcc, FontWeight.W500, c.button, c.buttonPressed, modifier, onClick)
}

/** A button for one of the actions that a page offers, such as "Switch folder…" or "Restore". */
@Composable
fun QuietButton(label: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val c = LocalQ.current
    Words(label, c.ink, FontWeight.W400, c.act, c.act, modifier, onClick)
}

@Composable
private fun Words(label: String, color: Color, weight: FontWeight, fill: Color, pressed: Color, modifier: Modifier, onClick: () -> Unit) {
    Box(
        modifier.height(CONTROL).clip(ROUND).background(fill).tap(ROUND, pressed = pressed, onClick = onClick).padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) { Txt(label, BODY, color, weight = weight, maxLines = 1) }
}

/**
 * A single-line text field on a quiet fill. It gets a line in the accent while it has the focus,
 * and in the error colour while its value is wrong. [label] is what TalkBack calls it, and [hint]
 * shows while the field is empty. A [secret] shows dots. [end] stands after the text.
 */
@Composable
fun Field(
    value: String,
    label: String,
    hint: String,
    modifier: Modifier = Modifier,
    bad: Boolean = false,
    secret: Boolean = false,
    keyboard: KeyboardOptions = KeyboardOptions(autoCorrectEnabled = false),
    actions: KeyboardActions = KeyboardActions.Default,
    focus: FocusRequester? = null,
    end: (@Composable () -> Unit)? = null,
    onChange: (String) -> Unit,
) {
    val c = LocalQ.current
    val src = remember { MutableInteractionSource() }
    val focused by src.collectIsFocusedAsState()
    val edge = if (bad) c.err else if (focused) c.acc else Color.Transparent
    BasicTextField(
        value = value,
        onValueChange = onChange,
        singleLine = true,
        textStyle = TextStyle(fontFamily = QFonts.sans, fontSize = BODY, color = c.ink),
        cursorBrush = SolidColor(c.acc),
        visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = keyboard,
        keyboardActions = actions,
        interactionSource = src,
        modifier = modifier
            .semantics { contentDescription = label }
            .let { if (focus != null) it.focusRequester(focus) else it },
        decorationBox = { inner ->
            // The box is a part of the field, so a press anywhere on it starts the typing.
            Row(
                Modifier.height(CONTROL).background(c.act, ROUND).border(1.5.dp, edge, ROUND).padding(start = 12.dp, end = if (end == null) 12.dp else 0.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                    if (value.isEmpty()) Txt(hint, BODY, c.hint, maxLines = 1)
                    inner()
                }
                end?.invoke()
            }
        },
    )
}

// ---- Text decorations ------------------------------------------------------------------------

enum class DecoKind { Underline, Box, LineBg }

/**
 * A decoration that a span style can't draw: a link underline with an offset and its own color,
 * a rounded background behind a tag or inline code, or a full-width background behind a code line.
 * [em] is the font size of the decorated text, relative to the base text style. The [first] and
 * the [last] line of a code block have the round corners of the block.
 */
class Deco(
    val start: Int,
    val end: Int,
    val color: Color,
    val kind: DecoKind,
    val dashed: Boolean = false,
    val radius: Dp = 0.dp,
    val em: Float = 1f,
    val padV: Float = 0f,
    val first: Boolean = false,
    val last: Boolean = false,
)

/** How far the background of a code block goes past the text on each side. */
private val CODE_PAD = 12.dp

class Rich(val text: androidx.compose.ui.text.AnnotatedString, val decos: List<Deco>)

/** The decorations that touch the characters from [start] to [end]. An empty code line at [end] counts too. */
internal fun decosIn(decos: List<Deco>, start: Int, end: Int): List<Deco> = decos.filter { it.end >= start && it.start <= end }

/**
 * Draws the decorations of the lines between the heights [from] and [to]. Each decoration measures
 * its line, and a long note has thousands, so the editor leaves out the ones far from the view.
 */
fun DrawScope.drawDecos(l: TextLayoutResult, decos: List<Deco>, basePx: Float, from: Float = 0f, to: Float = l.size.height.toFloat()) {
    val len = l.layoutInput.text.length
    val one = 1.dp.toPx()
    val start = l.getLineStart(l.getLineForVerticalPosition(from))
    val end = l.getLineEnd(l.getLineForVerticalPosition(to))
    for (d in decosIn(decos, start, end)) {
        if (d.start > len || d.end > len || d.end < d.start) continue
        when (d.kind) {
            DecoKind.LineBg -> {
                val l0 = l.getLineForOffset(d.start)
                val l1 = l.getLineForOffset(max(d.start, d.end - 1))
                val top = l.getLineTop(l0)
                val bottom = l.getLineBottom(l1)
                val pad = CODE_PAD.toPx()
                val r = CornerRadius(6 * one, 6 * one)
                val head = if (d.first) r else CornerRadius.Zero
                val foot = if (d.last) r else CornerRadius.Zero
                val block = Path().apply { addRoundRect(RoundRect(Rect(-pad, top, size.width + pad, bottom), head, head, foot, foot)) }
                drawPath(block, d.color)
            }
            else -> {
                if (d.end <= d.start) continue
                val l0 = l.getLineForOffset(d.start)
                val l1 = l.getLineForOffset(d.end - 1)
                val fs = basePx * d.em
                for (li in l0..l1) {
                    val s = max(d.start, l.getLineStart(li))
                    val e = min(d.end, l.getLineEnd(li, visibleEnd = true))
                    if (e <= s) continue
                    val x0 = l.getBoundingBox(s).left
                    val x1 = l.getBoundingBox(e - 1).right
                    val base = l.getLineBaseline(li)
                    if (d.kind == DecoKind.Underline) {
                        val y = base + 3 * one
                        drawLine(
                            d.color, Offset(x0, y), Offset(x1, y), strokeWidth = one,
                            pathEffect = if (d.dashed) PathEffect.dashPathEffect(floatArrayOf(3 * one, 2 * one)) else null,
                        )
                    } else {
                        val pad = fs * d.padV
                        val top = base - fs * 0.98f - pad
                        val bottom = base + fs * 0.3f + pad
                        val r = d.radius.toPx()
                        drawRoundRect(d.color, Offset(x0, top), Size(x1 - x0, bottom - top), CornerRadius(r, r))
                    }
                }
            }
        }
    }
}

