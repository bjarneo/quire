//! The window's view.

mod drawer;
pub mod editor;
mod foot;
mod lock;
mod outline;
mod palette;
mod preview;
pub mod scroll_bar;
mod select;
mod settings;
mod settings_mcp;
pub mod settings_sync;
mod sidebar;
mod titlebar;
mod welcome;
pub mod widgets;

pub use editor::follow_link_at_caret;

use rune::{Cx, El, TextStyle, col, row};

use crate::app::{App, Screen};
use crate::theme::{self, Pal};

/// The width of the sidebar, beside the note or over it.
pub const SIDE_W: f32 = 248.0;
/// The width of the outline.
pub const OUTLINE_W: f32 = 236.0;
/// The narrowest window with the sidebar beside the note. In a narrower window the sidebar opens
/// over the note.
pub const DOCK_W: f32 = 800.0;
/// The height of the title bar, and of the line under the note.
pub const BAR_H: f32 = 42.0;
/// The height of a line of the tree, the outline and the tags. It is the line height of the note
/// at the standard size, so the two share one rhythm.
pub const ROW_H: f32 = 28.0;

/// Whether a window `w` points wide has room for the outline beside the note.
pub fn outline_fits(w: f32, sidebar: bool) -> bool {
    w - if sidebar { SIDE_W } else { 0.0 } - OUTLINE_W >= 520.0
}

/// What every builder reads: the state, the palette and the window size.
#[derive(Clone, Copy)]
pub struct V<'a> {
    pub s: &'a App,
    pub p: &'static Pal,
    pub dark: bool,
    pub vw: f32,
    pub vh: f32,
    /// Space the platform's own window buttons take at the trailing edge (Windows).
    pub trailing: f32,
    /// The heading at the top of the preview, for the outline's dot.
    pub prev_head: usize,
}

impl V<'_> {
    pub fn is_vault(&self) -> bool {
        self.s.screen == Screen::Vault
    }
    pub fn has_doc(&self) -> bool {
        self.is_vault() && self.s.active.as_ref().is_some_and(|a| self.s.files().contains_key(a))
    }
    pub fn focus(&self) -> bool {
        self.is_vault() && self.s.focus && self.has_doc()
    }
    /// The sidebar stands beside the note.
    pub fn left_visible(&self) -> bool {
        self.is_vault() && self.s.persist.left_open && !self.focus() && self.vw >= DOCK_W
    }
    /// The sidebar lies over the note.
    pub fn drawer(&self) -> bool {
        self.is_vault() && self.s.drawer && !self.focus() && self.vw < DOCK_W
    }
    pub fn right_visible(&self) -> bool {
        self.is_vault() && self.s.persist.right_open && !self.focus() && self.has_doc() && outline_fits(self.vw, self.left_visible())
    }
    /// Where the area of the note starts, and its width.
    fn note_area(&self) -> (f32, f32) {
        let x = if self.left_visible() { SIDE_W } else { 0.0 };
        (x, self.vw - x - if self.right_visible() { OUTLINE_W } else { 0.0 })
    }
    /// The least space at each side of the text. Without the sidebar, the text starts under the
    /// first name in the title bar, which stands after the sidebar button.
    pub fn pad_x(&self) -> f32 {
        if self.focus() {
            return (self.vw * 0.06).clamp(20.0, 64.0);
        }
        let least = if self.left_visible() { 24.0 } else { 44.0 };
        (self.note_area().1 * 0.063).clamp(least, 56.0)
    }
    /// The widest that the column of the text gets, with the space at its sides. None when the
    /// text takes the whole width.
    pub fn column_w(&self) -> Option<f32> {
        let set = self.s.settings();
        let letters = if self.focus() { 68.0 } else { 72.0 };
        (set.width == "readable").then(|| set.size as f32 * 0.6 * letters + 2.0 * self.pad_x())
    }
    /// Where the text starts, from the left edge of the window. The names of the open notes and
    /// the buttons under the note start there too.
    pub fn text_x(&self) -> f32 {
        let (x, w) = self.note_area();
        x + self.column_w().map_or(0.0, |c| ((w - c) / 2.0).max(0.0)) + self.pad_x()
    }
}

/// Where a text's baseline sits below its box top, for CSS `align-items: baseline` rows.
pub fn baseline(style: TextStyle) -> f32 {
    let (asc, desc) = theme::metrics(style.family);
    let (a, d) = (theme::px(asc * style.size), theme::px(desc * style.size));
    (style.line_px() - a - d) / 2.0 + a
}

/// The top margin that puts `small`'s baseline on `big`'s.
pub fn baseline_shift(big: TextStyle, small: TextStyle) -> f32 {
    (baseline(big) - baseline(small)).max(0.0)
}

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    theme::set_scale(cx.env().scale);
    let p = s.palette(cx.system_dark());
    let dark = p.dark;
    s.sys_dark.set(cx.system_dark());
    let [vw, vh] = cx.layout_size("root").unwrap_or([1280.0, 800.0]);
    let trailing = cx.chrome_insets().trailing;
    s.view_w.set(vw);
    s.view_h.set(vh);
    let prev_head = preview_head(s, cx);
    let v = V { s, p, dark, vw, vh, trailing, prev_head };
    cx.caption_color(p.ink2);
    cx.focus_ring(2.0, 1.0, p.acc.alpha(0.75));
    cx.help_look(help_look(p));

    let mut root = col().key("root").w_full().h_full().fill(p.bg);
    root = match s.screen {
        Screen::Welcome => root.child(welcome::welcome(v)),
        Screen::Vault => root.child(titlebar::titlebar(v)).child(editor::body(v)),
    };
    if v.drawer() {
        root = root.child(drawer::drawer(v));
    }
    if s.vault_menu && (v.left_visible() || v.drawer()) {
        root = root.child(sidebar::vault_menu(v));
    }
    if s.fmt_menu && foot::shows_format(v) {
        root = root.child(foot::format_menu(v));
    }
    if s.tree_menu.is_some() {
        root = root.child(sidebar::tree_menu(v));
    }
    if s.lock_dialog.is_some() {
        root = root.child(lock::dialog(v));
    }
    if s.dragging.as_ref().is_some_and(|d| d.active) {
        root = root.child(sidebar::drag_ghost(v));
    }
    if s.palette.is_some() {
        root = root.child(palette::palette(v));
    }
    if s.settings_open && v.is_vault() {
        root = root.child(settings::settings(v));
        if let Some(m) = select::menu(v) {
            root = root.child(m);
        }
    }
    if let Some(n) = &s.notice {
        root = root.child(notice(v, n));
    }
    root
}

/// The last preview heading whose top is above the viewport's top plus 100 points.
fn preview_head(s: &App, cx: &mut Cx<App>) -> usize {
    if s.screen != Screen::Vault || s.mode != crate::app::Mode::Preview || !s.persist.right_open {
        return 0;
    }
    let Some(line) = cx.window_layout_with("doc-scroll", |r| r[1] + 100.0) else { return 0 };
    let mut cur = 0;
    for (i, h) in crate::md::headings(s.active_text()).iter().enumerate() {
        // The view runs again when a heading passes the line, and not at each step of a scroll.
        if cx.window_layout_with(&format!("pv-{}", h.line), move |r| r[1] <= line) == Some(true) {
            cur = i;
        }
    }
    cur
}

/// The tooltips: a small card of the menus' surface. The shortcut follows the text in the
/// type that every shortcut in the window has.
fn help_look(p: &Pal) -> rune::HelpLook {
    rune::HelpLook::system(p.dark)
        .fill(p.raised)
        .ink(p.ink)
        .ring(1.0, p.ring)
        .radius(7.0)
        .padding(9.0, 5.0)
        .font(theme::sans(12.0, 400.0))
        .gap(7.0)
        .delay(0.45)
        .skip_delay(0.4)
        .fade(0.12, 0.08, 0.97)
        .shadows(theme::bar_shadows(p).into_iter().skip(1))
        .keycaps(rune::Color::TRANSPARENT, p.hint, theme::sans(12.0, 400.0), false)
        .keycap_shape(15.0, 0.0, 0.0, 4.0, 9.0)
}

fn notice(v: V, msg: &str) -> El {
    let p = v.p;
    widgets::floating(p, row(), theme::menu_shadows(p))
        .key("notice")
        .pin(None, None, Some(16.0), Some(BAR_H + 6.0))
        .w(360.0)
        .items_start()
        .gap(8.0)
        .py(11.0)
        .pl(16.0)
        .pr(9.0)
        .radius(10.0)
        .paint_order(60)
        .transition(rune::Transition::offset(0.0, 8.0).combined(rune::Transition::opacity()))
        .child(widgets::label(msg, theme::sans(13.0, 400.0).lh(19.0), p.ink).wrap().grow(1.0).shrink())
        .child(
            row()
                .key("notice-x")
                .size(22.0, 22.0)
                .mt(-1.5)
                .center()
                .radius(6.0)
                .hover(p.hover)
                .press(p.act)
                .hover_group()
                .role("button")
                .label("Dismiss")
                .on_press(|s: &mut App| s.notice = None)
                .child(rune::icon(&widgets::CLOSE, 8.0).color(p.mute).group_color(p.ink)),
        )
}
