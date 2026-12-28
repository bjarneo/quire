//! Small pieces that the screens share: the icons, the menus, the buttons and the switches.

use rune::{Color, El, Icon, Shadow, TextStyle, Transition, Tx, Vec2, col, el, icon, row, text};

use crate::app::App;
use crate::theme::{self, Pal, sans};

macro_rules! svg {
    ($name:ident, $view:expr, $body:expr) => {
        pub static $name: Icon = Icon { name: stringify!($name), view: $view, body: $body };
    };
}

svg!(SIDEBAR_LEFT, 16.0, r#"<rect x="2" y="3" width="12" height="10" rx="2" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M6 3v10" fill="none" stroke="currentColor" stroke-width="1.3"/>"#);
svg!(CLOSE, 8.0, r#"<path d="M1 1l6 6M7 1L1 7" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#);
svg!(PLUS, 12.0, r#"<path d="M6 1.5v9M1.5 6h9" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#);
svg!(MINUS, 12.0, r#"<path d="M1.5 6h9" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#);
svg!(CHEVRON_DOWN, 10.0, r#"<path d="M2 3.5l3 3 3-3" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#);
svg!(CHEVRON_RIGHT, 8.0, r#"<path d="M2.5 1l3 3-3 3" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"#);
svg!(SEARCH, 16.0, r#"<circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M10.5 10.5L14 14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#);
// Three dots: a menu with more.
svg!(MORE, 16.0, r#"<circle cx="3.4" cy="8" r="1.2" fill="currentColor"/><circle cx="8" cy="8" r="1.2" fill="currentColor"/><circle cx="12.6" cy="8" r="1.2" fill="currentColor"/>"#);
// A pencil: back to the source.
svg!(PENCIL, 16.0, r#"<path d="M2.9 13.1l.8-3.2 6.9-6.9a1.45 1.45 0 0 1 2.05 0l.35.35a1.45 1.45 0 0 1 0 2.05l-6.9 6.9zM9.3 4.3l2.4 2.4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#);
svg!(EYE, 16.0, r#"<path d="M1.5 8s2.4-4.5 6.5-4.5S14.5 8 14.5 8s-2.4 4.5-6.5 4.5S1.5 8 1.5 8z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/><circle cx="8" cy="8" r="2" fill="none" stroke="currentColor" stroke-width="1.3"/>"#);
// The formatting toolbar.
svg!(BOLD, 16.0, r#"<path d="M4.8 2.8h3.9a2.6 2.6 0 0 1 0 5.2H4.8zM4.8 8h4.6a2.6 2.6 0 0 1 0 5.2H4.8z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/>"#);
svg!(ITALIC, 16.0, r#"<path d="M7 2.8h5.2M3.8 13.2H9M9.6 2.8L6.4 13.2" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#);
svg!(HEADING, 16.0, r#"<path d="M4 3v10M12 3v10M4 8h8" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#);
svg!(LINK, 16.0, r#"<path d="M6.9 9.1a2.6 2.6 0 0 0 3.7 0l2.1-2.1a2.6 2.6 0 0 0-3.7-3.7l-.7.7M9.1 6.9a2.6 2.6 0 0 0-3.7 0L3.3 9a2.6 2.6 0 0 0 3.7 3.7l.7-.7" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#);
svg!(BULLETS, 16.0, r#"<circle cx="3.2" cy="4" r="1" fill="currentColor"/><circle cx="3.2" cy="8" r="1" fill="currentColor"/><circle cx="3.2" cy="12" r="1" fill="currentColor"/><path d="M6.2 4h7.6M6.2 8h7.6M6.2 12h7.6" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#);
svg!(TASK, 16.0, r#"<rect x="2.6" y="2.6" width="10.8" height="10.8" rx="2.4" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M5.3 8.2l1.9 1.9 3.6-4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#);
// A picture with a hill and a sun: insert an image.
svg!(IMAGE, 16.0, r#"<rect x="2" y="3" width="12" height="10" rx="2" fill="none" stroke="currentColor" stroke-width="1.3"/><circle cx="10.5" cy="6.2" r="1.2" fill="none" stroke="currentColor" stroke-width="1.2"/><path d="M2.6 11.6l3.6-3.7 2.6 2.6 1.6-1.5 3 2.8" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" stroke-linecap="round"/>"#);
// A microphone: dictation.
svg!(MIC, 16.0, r#"<rect x="5.75" y="1.75" width="4.5" height="8" rx="2.25" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M3.25 7.5a4.75 4.75 0 0 0 9.5 0M8 12.25v2" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#);
// Four corners of a frame: focus mode.
svg!(FOCUS, 16.0, r#"<path d="M2.5 6V4a1.5 1.5 0 0 1 1.5-1.5h2M10 2.5h2A1.5 1.5 0 0 1 13.5 4v2M13.5 10v2a1.5 1.5 0 0 1-1.5 1.5h-2M6 13.5H4A1.5 1.5 0 0 1 2.5 12v-2" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#);
// The logo's mark: three sheets in a stack, the violet one in front (assets/brand).
svg!(MARK, 100.0, r##"<rect x="38" y="10" width="46" height="60" rx="6" fill="#e1dbcf"/><rect x="27" y="20" width="46" height="60" rx="6" fill="#c9bfae"/><rect x="16" y="30" width="46" height="60" rx="6" fill="#7a4fba"/>"##);
svg!(MARK_ON_INK, 100.0, r##"<rect x="38" y="10" width="46" height="60" rx="6" fill="#3a352e"/><rect x="27" y="20" width="46" height="60" rx="6" fill="#5f584e"/><rect x="16" y="30" width="46" height="60" rx="6" fill="#b597e8"/>"##);
svg!(CHECK, 10.0, r#"<path d="M1.5 5.2l2.4 2.4L8.5 2.6" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#);

/// A one-line text. Monospaced text gets its exact CSS width (0.6 em a character), because
/// Rune rounds text boxes up to device pixels and those fractions add up along a row.
pub fn label(s: impl Into<String>, style: TextStyle, c: Color) -> El {
    let s: String = s.into();
    let mono = matches!(style.family, rune::Family::Named("IBM Plex Mono" | "Courier Prime" | "Spline Sans Mono"));
    let n = s.chars().count();
    let ascii = in_mono_face(&s);
    let e = text(s).font(style).color(c);
    // Only ASCII is sure to come from the mono face; arrows fall back to other fonts.
    if mono && n > 0 && ascii { e.w(n as f32 * 0.6 * style.size) } else { e }
}

/// Whether every character is in the mono face, so it is exactly 0.6 em wide.
fn in_mono_face(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii() || "↑↓←→↵·…“”‘’".contains(c))
}

/// `e` with each of `shadows` under it.
pub fn shadows(e: El, shadows: impl IntoIterator<Item = Shadow>) -> El {
    shadows.into_iter().fold(e, |e, s| e.box_shadow(s))
}

/// A surface that floats over the window: a menu, a dialog, a notice. `lift` is one of the
/// shadow sets in `theme.rs`.
pub fn floating(p: &Pal, e: El, lift: [Shadow; 3]) -> El {
    shadows(e.fill(p.raised), lift)
}

/// A menu grows out of its top left corner, where the pointer or the button is.
pub fn menu_motion() -> Transition {
    Transition::scale_anchor(0.97, Vec2 { x: 0.0, y: 0.0 })
}

/// A dialog settles into its place.
pub fn dialog_motion() -> Transition {
    Transition::scale(0.985)
}

/// The surface of a menu. The arrow keys move through its lines.
pub fn menu_panel(p: &Pal, key: &str, w: f32) -> El {
    floating(p, col(), theme::menu_shadows(p)).key(key).w(w).padding(5.0).radius(10.0).transition(menu_motion()).role("menu").focus_group()
}

/// The box of a line of a menu.
pub fn menu_box(p: &Pal, key: impl Into<String>) -> El {
    row().key(key.into()).w_full().h(30.0).px(10.0).center_y().radius(6.0).focusable(true).focus_highlight(p.hover).press(p.act)
}

/// One line of a menu.
pub fn menu_item(p: &Pal, key: impl Into<String>, text_: &str, color: Color) -> El {
    menu_box(p, key).role("menuitem").label(text_).child(label(text_, sans(13.0, 400.0), color))
}

/// `item` with its shortcut at the right end.
pub fn menu_keys(p: &Pal, item: El, keys: &[&str]) -> El {
    item.child(el().grow(1.0)).child(label(crate::keys::k(keys), sans(12.0, 400.0), p.hint))
}

/// The line between two groups of a menu.
pub fn menu_line(p: &Pal, key: &str) -> El {
    el().key(key).h(1.0).mx(10.0).my(4.0).fill(p.ring)
}

/// The box of a single-line text field: a quiet fill. It gets a line in the accent while the
/// field has the focus, and in the error colour while its value is wrong.
pub fn field_box(p: &Pal, key: impl Into<String>, bad: bool) -> El {
    row()
        .key(key.into())
        .w_full()
        .h(CONTROL)
        .center_y()
        .radius(6.0)
        .fill(p.act)
        .border(1.0, if bad { p.err } else { Color::TRANSPARENT })
        .border_layout()
        .focus_within_ring(1.5, -1.5, if bad { p.err } else { p.acc })
}

/// A square icon button: 28 by 28, radius 6, muted, ink on hover.
pub fn icon_button(p: &Pal, key: &str, glyph: &'static Icon, size: f32, help: &str) -> El {
    row()
        .key(key)
        .size(28.0, 28.0)
        .center()
        .radius(6.0)
        .hover(p.hover)
        .press(p.act)
        .hover_group()
        .role("button")
        .label(help)
        .help(help)
        .child(icon(glyph, size).color(p.mute).group_color(p.ink))
}

/// The height of a button with words, a field and a switch of values.
pub const CONTROL: f32 = 30.0;
/// The space between the word of a value and the edges of its fill.
pub const SEG_PAD: f32 = 11.0;

/// One value of a segmented control.
pub struct Seg {
    pub label: String,
    pub on: bool,
    pub run: Box<dyn Fn(&mut App, &mut Tx)>,
}

pub fn seg(label: impl Into<String>, on: bool, run: impl Fn(&mut App, &mut Tx) + 'static) -> Seg {
    Seg { label: label.into(), on, run: Box::new(run) }
}

/// The values of a setting side by side. The one that is on has a fill and the ink colour.
pub fn segmented(p: &Pal, key: &str, segs: Vec<Seg>) -> El {
    let mut r = row().key(key).gap(2.0).role("radiogroup");
    for (i, Seg { label: words, on, run }) in segs.into_iter().enumerate() {
        let mut b = row()
            .key(format!("{key}-{i}"))
            .h(CONTROL)
            .px(SEG_PAD)
            .center()
            .radius(6.0)
            .hover_group()
            .role("radio")
            .checked(on)
            .label(words.clone())
            .on_press_tx(move |s: &mut App, tx| run(s, tx))
            .child(label(words, sans(13.0, 400.0), if on { p.ink } else { p.mute }).group_color(p.ink));
        b = if on { b.fill(p.act) } else { b.hover(p.hover).press(p.act) };
        r = r.child(b);
    }
    r
}

/// A 34 by 20 switch.
pub fn switch(p: &Pal, key: &str, on: bool, label_text: &str, run: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    el().key(key)
        .size(34.0, 20.0)
        .radius(10.0)
        .fill(if on { p.button } else { p.mark })
        .role("switch")
        .checked(on)
        .label(label_text)
        .on_press_tx(move |s: &mut App, tx| run(s, tx))
        .child(el().key("knob").size(16.0, 16.0).radius(8.0).fill(Color::WHITE).box_shadow(theme::knob_shadow()).absolute(if on { 16.0 } else { 2.0 }, 2.0))
}

/// A line with a box to tick at its left end.
pub fn check_line(p: &Pal, key: impl Into<String>, words: &str, on: bool) -> El {
    let mut tick = row().key("box").size(16.0, 16.0).center().radius(4.0).border(1.5, if on { p.button } else { p.mark }).border_layout();
    if on {
        tick = tick.fill(p.button).child(icon(&CHECK, 10.0).color(p.on_acc));
    }
    row()
        .key(key.into())
        .h(28.0)
        .px(8.0)
        .mx(-8.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .hover(p.hover)
        .press(p.act)
        .hover_group()
        .role("checkbox")
        .checked(on)
        .label(words)
        .child(tick)
        .child(text(words).font(sans(13.0, 400.0)).color(p.ink).truncate().help_when_truncated(words).shrink().min_w(0.0))
}

/// A button for one of the actions that a page offers, such as "Switch folder…" or "Restore".
pub fn quiet_button(p: &Pal, key: &str, text_: &str, run: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    row()
        .key(key)
        .h(CONTROL)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(p.act)
        .hover(p.hover)
        .press(p.act)
        .role("button")
        .label(text_)
        .on_press_tx(move |s: &mut App, tx| run(s, tx))
        .child(label(text_, sans(13.0, 400.0), p.ink))
}

/// The button for the main action of a page or a dialog, in the solid accent.
pub fn primary_button(p: &Pal, key: &str, text_: &str, run: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    row()
        .key(key)
        .h(CONTROL)
        .px(14.0)
        .center()
        .radius(6.0)
        .fill(p.button)
        .hover(p.button_hover)
        .press(p.button_press())
        .role("button")
        .label(text_)
        .on_press_tx(move |s: &mut App, tx| run(s, tx))
        .child(label(text_, sans(13.0, 500.0), p.on_acc))
}
