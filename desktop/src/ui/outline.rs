//! The right panel: the headings of the note, and the notes that link to it.

use rune::{El, ScrollSpec, col, row, text};

use super::scroll_bar::scroll_area;
use super::{OUTLINE_W, ROW_H, V};
use crate::app::{App, Mode};
use crate::md;
use crate::theme::sans;

/// The space between a row's fill and the edges of the panel, and between the fill and its text.
const EDGE: f32 = 6.0;
const TEXT: f32 = 10.0;
/// How far each level of the headings stands in.
const STEP: f32 = 14.0;

/// The heading that the caret or the top of the preview is under.
fn current(v: V, heads: &[md::Heading]) -> Option<usize> {
    let s = v.s;
    if s.mode == Mode::Preview {
        return heads.len().checked_sub(1).map(|last| v.prev_head.min(last));
    }
    let doc = s.active_text();
    let caret = s.active.as_ref().and_then(|a| s.edits.get(a)).map_or(0, |e| e.focus.min(doc.len()));
    let (line, _) = md::line_col(doc, caret);
    heads.iter().rposition(|h| h.line <= line)
}

pub fn outline(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let heads = md::headings(s.active_text());
    let current = current(v, &heads);
    let line = |key: String, words: &str, inset: f32, on: bool| {
        row()
            .key(key)
            .h(ROW_H)
            .mx(EDGE)
            .pl(TEXT + inset)
            .pr(TEXT)
            .center_y()
            .radius(6.0)
            .hover(p.hover)
            .press(p.act)
            .hover_group()
            .role("button")
            .label(words.to_string())
            .child(
                text(words)
                    .key(if on { "here" } else { "name" })
                    .font(sans(13.0, if on { 500.0 } else { 400.0 }))
                    .color(if on { p.ink } else { p.mute })
                    .group_color(p.ink)
                    .truncate()
                    .help_when_truncated(words)
                    .shrink()
                    .min_w(0.0),
            )
    };
    let quiet = |t: &str| row().h(ROW_H).mx(EDGE).px(TEXT).center_y().child(text(t).font(sans(13.0, 400.0)).color(p.mute));

    // The rows of another note land at once, as its text does.
    let mut c = col().key("outline-list").w_full().pt(14.0).pb(14.0).instant_changes();
    let top = heads.iter().map(|h| h.level).min().unwrap_or(1);
    for (i, h) in heads.iter().enumerate() {
        let at = h.line;
        c = c.child(line(format!("ol-{i}"), &h.text, (h.level - top) as f32 * STEP, current == Some(i)).on_press_tx(move |s: &mut App, tx| s.jump(at, tx)));
    }
    if heads.is_empty() {
        c = c.child(quiet("No headings"));
    }
    let linked = s.vault.as_ref().zip(s.active.as_ref()).map(|(v, a)| v.files.backlinks(a)).unwrap_or_default();
    let mut back: Vec<&(String, usize)> = linked.iter().collect();
    if let Some(vault) = &s.vault {
        back.sort_by_key(|(p, _)| (vault.born.get(p).copied().unwrap_or(u128::MAX), p));
    }
    if !back.is_empty() {
        c = c.child(quiet("Linked from").mt(ROW_H));
    }
    for (i, (from, _)) in back.iter().enumerate() {
        let path = from.clone();
        c = c.child(line(format!("bl-{i}"), md::base(from), STEP, false).on_press_tx(move |s: &mut App, tx| s.open_file(&path, None, tx)));
    }
    let list = scroll_area(v, "outline-scroll", col().scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(20.0).child(c));
    col().key("outline").preserve_focus_on_press(true).w(OUTLINE_W).h_full().min_h(0.0).child(list)
}
