//! The line under the note, as wide as the text. The format buttons stand at the left. The count
//! of words stands at the right, and the state of a sync before it when there is one to tell.

use rune::{Align, El, Icon, Side, el, row, text};

use super::editor::{group, link_at_caret};
use super::widgets::{BOLD, BULLETS, HEADING, IMAGE, ITALIC, LINK, MIC, MORE, TASK, icon_button, label, menu_item, menu_panel};
use super::{BAR_H, V};
use crate::app::{App, Mode, Sec};
use crate::format::Fmt;
use crate::keys::{k, mod_click};
use crate::md;
use crate::theme::sans;

/// Whether the format buttons show: source mode, the setting on, and a note open that is not
/// locked. Focus mode has no line under the note.
pub fn shows_format(v: V) -> bool {
    let s = v.s;
    let locked = s.active.as_deref().is_some_and(|a| s.note_locked(a));
    v.has_doc() && !v.focus() && s.mode == Mode::Source && s.settings().toolbar && !locked
}

pub fn foot(v: V) -> El {
    let mut line = row().key("foot-line").w_full().h(BAR_H).px(v.pad_x()).gap(16.0).center_y();
    if let Some(w) = v.column_w() {
        line = line.max_w(w);
    }
    if shows_format(v) {
        line = line.child(format_buttons(v));
    }
    // A press on the line leaves the keys in the note.
    row().key("foot").w_full().h(BAR_H).justify_center().preserve_focus_on_press(true).child(states(v, line))
}

/// The formats that a hand reaches for. The menu at the end has the others.
fn format_buttons(v: V) -> El {
    let p = v.p;
    let tool = |key: &str, glyph: &'static Icon, help: &str, keys: &[&str]| {
        let b = icon_button(p, key, glyph, 16.0, help).help_above();
        if keys.is_empty() { b } else { b.help_keys([k(keys)]) }
    };
    let fmt = |key: &str, glyph: &'static Icon, help: &str, keys: &[&str], f: Fmt| tool(key, glyph, help, keys).on_press_tx(move |s: &mut App, tx| s.format(f, tx));
    let mut more = tool("fmt-more", &MORE, "More formats", &[]).on_press(|s: &mut App| s.fmt_menu = !s.fmt_menu);
    if v.s.fmt_menu {
        more = more.fill(p.act);
    }
    let mut bar = row()
        .key("toolbar")
        // The first letter stands on the left edge of the text.
        .ml(-9.0)
        .center_y()
        .role("toolbar")
        .label("Formatting")
        .child(fmt("fmt-bold", &BOLD, "Bold", &["Mod", "B"], Fmt::Bold))
        .child(fmt("fmt-italic", &ITALIC, "Italic", &["Mod", "I"], Fmt::Italic))
        .child(fmt("fmt-heading", &HEADING, "Heading", &[], Fmt::Heading))
        .child(fmt("fmt-bullets", &BULLETS, "Bulleted list", &[], Fmt::Bullet))
        .child(fmt("fmt-task", &TASK, "Task", &[], Fmt::Task))
        .child(fmt("fmt-link", &LINK, "Link", &["Mod", "K"], Fmt::Link))
        .child(tool("fmt-image", &IMAGE, "Insert an image", &["Mod", "Shift", "I"]).on_press_tx(|s: &mut App, tx| s.pick_image(tx)));
    // Only macOS and Omarchy have dictation that the button can start.
    if let Some(kind) = v.s.dictation.kind {
        bar = bar.child(tool("fmt-dictate", &MIC, kind.help(), &[]).on_press_tx(|s: &mut App, tx| s.dictate(tx)));
    }
    bar.child(more)
}

/// The menu with the other formats.
pub fn format_menu(v: V) -> El {
    let p = v.p;
    let mut panel = menu_panel(p, "fmt-menu", 168.0).anchored("fmt-more", Side::Top, Align::Start, 6.0).modal_tx(true, |s: &mut App, tx| {
        s.fmt_menu = false;
        s.focus_editor(tx);
    });
    for (key, words, f) in [
        ("fmt-strike", "Strikethrough", Fmt::Strike),
        ("fmt-numbers", "Numbered list", Fmt::Number),
        ("fmt-quote", "Quote", Fmt::Quote),
        ("fmt-code", "Code", Fmt::Code),
        ("fmt-wiki", "Note link", Fmt::Wiki),
    ] {
        panel = panel.child(menu_item(p, key, words, p.ink).on_press_tx(move |s: &mut App, tx| {
            s.fmt_menu = false;
            s.format(f, tx);
        }));
    }
    el().key("fmt-menu-layer").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).paint_order(31).child(panel)
}

/// `line` with what the note and its sync have to tell, at the right end.
fn states(v: V, line: El) -> El {
    let p = v.p;
    let s = v.s;
    let line = line.child(el().grow(1.0));
    // The text of a locked note is sealed, so it has no words to count.
    if s.active.as_deref().is_some_and(|a| s.note_locked(a)) {
        return line;
    }
    let style = sans(12.0, 400.0).features("'tnum' 1");
    let doc = s.active_text();
    let edit = s.active.as_ref().and_then(|a| s.edits.get(a));
    let (a, b) = edit.map_or((0, 0), |e| (e.anchor.min(e.focus).min(doc.len()), e.anchor.max(e.focus).min(doc.len())));
    let caret = edit.map_or(0, |e| e.focus.min(doc.len()));
    let mut line = line;
    if s.mode == Mode::Source
        && let Some(t) = link_at_caret(doc, caret)
    {
        let does = if s.names.resolve(&t).is_some() { "opens" } else { "makes" };
        line = line.child(text(format!("{} {does} “{t}”", mod_click())).font(style).color(p.mute).truncate().shrink().min_w(0.0));
    }
    let sync = s.sync_label();
    if let Some((words, busy, failed)) = sync.as_ref().filter(|(_, busy, failed)| *busy || *failed) {
        let color = if *failed { p.err } else { p.mute };
        let mut b = row()
            .key("sync-state")
            .role("button")
            .label(words.clone())
            .hover_group()
            .on_press(|s: &mut App| {
                s.open_settings();
                s.set_sec = Sec::Sync;
            })
            .child(label(words.clone(), style, color).group_color(if *failed { p.err } else { p.ink }));
        if let Some(e) = s.sync.error.as_ref().filter(|_| !busy) {
            b = b.help(e.clone()).help_above();
        }
        line = line.child(b);
    }
    let n = md::words(doc);
    let words = |n: usize| if n == 1 { "word" } else { "words" };
    let count = if a < b { format!("{} of {} {}", group(md::words(&doc[a..b])), group(n), words(n)) } else { format!("{} {}", group(n), words(n)) };
    // The rest of the numbers waits in the tooltip.
    let mut more = Vec::new();
    if s.mode == Mode::Source {
        let (at, start) = md::line_col(doc, caret);
        more.push(format!("Line {}, column {}", at + 1, doc[start..caret].chars().count() + 1));
    }
    if n > 0 {
        more.push(format!("{} min read", ((n as f32 / 230.0).round() as usize).max(1)));
    }
    if let Some((words, false, false)) = sync {
        more.push(words);
    }
    line.child(label(count, style, p.mute).key("words").help(more.join(" · ")).help_above())
}
