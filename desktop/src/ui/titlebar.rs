//! The top band of the window. Over the sidebar it has the folder name, or the search field.
//! Over the text it has the names of the open notes, and at the right edge the note's buttons.

use rune::text::content_widths;
use rune::{El, Key, KeyEvent, PointerButton, TextEdit, Tx, el, icon, row, text, text_input};

use super::widgets::{CLOSE, EYE, FOCUS, MORE, PENCIL, PLUS, SIDEBAR_LEFT, icon_button, label};
use super::{BAR_H, SIDE_W, V, sidebar};
use crate::app::{App, Mode};
use crate::folders::MenuOn;
use crate::keys::k;
use crate::md;
use crate::theme::sans;

/// Where the sidebar button starts. On macOS the traffic lights stand before it. Windows draws
/// its buttons at the other end. On Linux the window manager closes and places the window, and
/// `Ctrl+Q` quits.
pub const LEFT: f32 = if cfg!(target_os = "macos") { 72.0 } else { 6.0 };
/// The width of an icon button.
const BUTTON: f32 = 28.0;

/// The widest name of a tab, and the narrowest that a long name gets when many notes are open.
const NAME_MAX: f32 = 200.0;
const NAME_MIN: f32 = 56.0;
/// The space before a name, and the space after it, where the close button stands.
#[derive(Clone, Copy)]
struct Space {
    before: f32,
    after: f32,
}
/// The space with room for all of the names, and without it.
const WIDE: Space = Space { before: 10.0, after: 24.0 };
const TIGHT: Space = Space { before: 2.0, after: 16.0 };

pub fn titlebar(v: V) -> El {
    if v.focus() { focus_bar(v) } else { bar(v) }
}

fn bar(v: V) -> El {
    row()
        .key("titlebar")
        .h(BAR_H)
        .w_full()
        .center_y()
        .window_drag()
        .preserve_focus_on_press(true)
        .paint_order(3)
        .child(left_zone(v, v.left_visible()))
        .child(tabs(v))
        .child(right_zone(v))
        .child(el().w(v.trailing))
}

/// The sidebar button, and with the sidebar open the row over the tree. The button stays in its
/// place when the sidebar opens and closes.
pub fn left_zone(v: V, open: bool) -> El {
    let help = if open { "Hide sidebar" } else { "Show sidebar" };
    let button = icon_button(v.p, "toggle-left", &SIDEBAR_LEFT, 16.0, help).help_keys([k(&["Mod", "\\"])]).on_press(|s: &mut App| s.toggle_left());
    let zone = row().key("left-zone").h(BAR_H).pl(LEFT).center_y().child(button);
    if open { zone.w(SIDE_W).child(sidebar::head(v)) } else { zone }
}

/// The names of the open notes. The first one stands over the left edge of the text while there
/// is room. With more notes the names move to the left, then closer together, then the long ones
/// get shorter, and then the row scrolls.
fn tabs(v: V) -> El {
    let s = v.s;
    let start = if v.left_visible() { SIDE_W } else { LEFT + BUTTON };
    let mut r = row().key("tabs").grow(1.0).min_w(0.0).h(BAR_H).center_y().child(el().key("tabs-start").grow(1.0).max_w((v.text_x() - WIDE.before - start).max(0.0)));
    let open: Vec<(&String, f32)> = s.tabs.iter().filter(|t| s.files().contains_key(*t)).map(|t| (t, name_w(v, t))).collect();
    if !open.is_empty() {
        let names: f32 = open.iter().map(|(_, w)| w).sum();
        let full = |space: Space| WIDE.before - space.before + names + open.len() as f32 * (space.before + space.after);
        let room = v.vw - v.trailing - start - BUTTON - right_w(v);
        let space = if full(WIDE) <= room { WIDE } else { TIGHT };
        let all = row()
            .key("tab-row")
            .h(BAR_H)
            .pl(WIDE.before - space.before)
            .center_y()
            .role("tablist")
            .children(open.iter().map(|(path, w)| tab(v, path, *w, space)));
        r = r.child(row().key("tab-strip").w(full(space)).shrink().min_w(0.0).h(BAR_H).scroll_x().scroll_edge_fade(20.0).child(all));
    }
    r.child(icon_button(v.p, "new-tab", &PLUS, 12.0, "New note").help_keys([k(&["Mod", "N"])]).on_press_tx(|s: &mut App, tx| s.new_note(None, tx)))
}

/// The room that a name takes when all of it shows. It is the same for the note on screen and
/// for the others, so no name moves when another note opens.
fn name_w(v: V, path: &str) -> f32 {
    let name = |t: &str| (content_widths(t, &[], sans(13.0, 500.0)).1 + 1.0).ceil();
    let w = match &v.s.renaming {
        Some(e) if v.s.active.as_deref() == Some(path) => name(&e.text).max(96.0) + 8.0,
        _ => name(md::base(path)),
    };
    w.min(NAME_MAX)
}

fn tab(v: V, path: &str, name: f32, space: Space) -> El {
    let p = v.p;
    let on = v.s.active.as_deref() == Some(path);
    let around = space.before + space.after;
    if let Some(edit) = v.s.renaming.as_ref().filter(|_| on) {
        return row().key(format!("tab:{path}")).h(BUTTON).w(name + around).no_window_drag().child(rename_box(v, edit, name).absolute(space.before - 8.0, 2.0));
    }
    let (open_path, menu_path, close_path) = (path.to_string(), path.to_string(), path.to_string());
    let close = row()
        .key("x")
        .size(space.after.min(20.0), 20.0)
        .center()
        .radius(6.0)
        .hover(p.hover)
        .press(p.act)
        .hover_group()
        .role("button")
        .label("Close")
        .help("Close")
        .on_press_tx(move |s: &mut App, tx| s.press_close_tab(&close_path, tx))
        .child(icon(&CLOSE, 8.0).color(p.mute).group_color(p.ink));
    row()
        .key(format!("tab:{path}"))
        .h(BUTTON)
        .w(name.min(NAME_MIN) + around)
        .grow(1.0)
        .max_w(name + around)
        .pl(space.before)
        .center_y()
        .hover_group()
        .role("tab")
        .label(md::base(path).to_string())
        .pointer_buttons([PointerButton::Primary, PointerButton::Middle])
        .no_window_drag()
        .on_press_tx(move |s: &mut App, tx| {
            if tx.button() == PointerButton::Middle {
                s.press_close_tab(&open_path, tx);
            } else if s.active.as_deref() != Some(open_path.as_str()) {
                s.open_file(&open_path, None, tx);
            } else {
                // The press took the keys from the note.
                s.focus_editor(tx);
            }
        })
        .on_double_press_tx(|s: &mut App, tx| s.start_rename(tx))
        .on_secondary_press(move |s: &mut App, at, _| s.open_tree_menu(MenuOn::Tab(menu_path.clone()), at.x, at.y))
        .child(
            text(md::base(path))
                .font(sans(13.0, if on { 500.0 } else { 400.0 }))
                .color(if on { p.ink } else { p.mute })
                .group_color(p.ink)
                .truncate()
                .help_when_truncated(md::base(path))
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
        // The button shows while the pointer is on the tab.
        .child(row().w(space.after).pl(if space.after > 20.0 { 2.0 } else { 0.0 }).group_opacity(0.0, 1.0).child(close))
}

/// The field in the tab of the note on screen while the note gets a new name. The letters stay
/// where they were.
fn rename_box(v: V, edit: &TextEdit, name: f32) -> El {
    let p = v.p;
    row().key("rename-box").w(name + 16.0).h(24.0).px(8.0).center_y().radius(6.0).fill(p.act).child(
        text_input(edit, sans(13.0, 500.0))
            .key("rename")
            .single_line()
            .w_full()
            .color(p.ink)
            .caret(p.ink, p.sel)
            .label("Name of the note")
            .on_edit(|s: &mut App| s.renaming.as_mut().unwrap_or(&mut s.closed_field))
            .on_submit(|s: &mut App, tx| s.commit_rename(tx))
            .on_input_key(|s: &mut App, ev: &KeyEvent, tx: &mut Tx| {
                if ev.key == Key::Escape {
                    s.cancel_rename(tx);
                    return true;
                }
                false
            })
            .on_window_focus(|_s: &mut App, _f, _tx| {}),
    )
}

/// The width of `right_zone`.
fn right_w(v: V) -> f32 {
    let buttons = if v.has_doc() { 3.0 * BUTTON + 4.0 } else { 0.0 };
    let update = if v.s.update.available.is_some() { content_widths(update_words(v), &[], sans(13.0, 500.0)).1.ceil() + 18.0 } else { 0.0 };
    8.0 + update + buttons + 6.0
}

fn update_words(v: V) -> &'static str {
    if v.s.update.applying() { "Updating…" } else { "Update" }
}

fn right_zone(v: V) -> El {
    let p = v.p;
    let s = v.s;
    // The buttons are in their place from the first frame, and do not slide into the window.
    let mut right = row().key("right-zone").h(BAR_H).pl(8.0).pr(6.0).gap(2.0).center_y().instant_changes();
    if let Some(rel) = &s.update.available {
        right = right.child(update_button(v, &rel.version));
    }
    if !v.has_doc() {
        return right;
    }
    // One button flips between the source and the preview. Its icon shows where it goes.
    let (glyph, help) = if s.mode == Mode::Source { (&EYE, "Show preview") } else { (&PENCIL, "Show source") };
    let menu_open = s.tree_menu.as_ref().is_some_and(|m| matches!(m.on, MenuOn::Bar(_)));
    let at = v.vw - v.trailing - 6.0 - sidebar::MENU_W;
    let mut more = icon_button(p, "note-menu", &MORE, 16.0, "More").on_press(move |s: &mut App| {
        if let Some(a) = s.active.clone() {
            s.open_tree_menu(MenuOn::Bar(a), at, BAR_H - 4.0);
        }
    });
    if menu_open {
        more = more.fill(p.act);
    }
    right
        .child(icon_button(p, "mode", glyph, 16.0, help).help_keys([k(&["Mod", "E"])]).role("switch").checked(s.mode == Mode::Preview).on_press_tx(|s: &mut App, tx| s.toggle_mode(tx)))
        .child(icon_button(p, "focus", &FOCUS, 16.0, "Focus mode").help_keys([k(&["Mod", "."])]).on_press_tx(|s: &mut App, tx| s.toggle_focus(tx)))
        .child(more)
}

/// The Update button: a newer release is out. A press installs it and restarts Quire.
fn update_button(v: V, version: &str) -> El {
    let p = v.p;
    let busy = v.s.update.applying();
    let help = format!("Quire {version} is out. Select to update.");
    let b = row()
        .key("update")
        .h(BUTTON)
        .px(8.0)
        .center_y()
        .radius(6.0)
        .role("button")
        .label(help.clone())
        .help(help)
        .child(label(update_words(v), sans(13.0, 500.0), p.acc));
    if busy { b } else { b.hover(p.hover).press(p.act).on_press_tx(|s: &mut App, tx| s.start_update(tx)) }
}

/// The band of focus mode. It is empty until the pointer comes to the top of the window.
fn focus_bar(v: V) -> El {
    let p = v.p;
    let leave = row()
        .key("leave-focus")
        .h(BUTTON)
        .px(10.0)
        .center()
        .radius(6.0)
        .hover(p.hover)
        .press(p.act)
        .hover_group()
        .role("button")
        .label("Leave focus")
        .on_press_tx(|s: &mut App, tx| s.toggle_focus(tx))
        .child(label("Leave focus", sans(13.0, 400.0), p.mute).group_color(p.ink));
    let slow = rune::Spring::new(0.25, 0.0);
    el().key("titlebar").h(BAR_H).w_full().window_drag().hover_group().hover_motion(slow, slow).child(
        row().key("focus-inner").h(BAR_H).w_full().pr(6.0).center_y().justify_end().group_opacity(0.0, 1.0).child(leave).child(el().w(v.trailing)),
    )
}
