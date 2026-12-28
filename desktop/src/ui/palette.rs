//! The quick switcher and the command palette: a field, and the list of what it finds.

use rune::{Color, El, Key, KeyEvent, ScrollSpec, Span, Tx, col, el, rich, row, text_input};

use super::V;
use super::scroll_bar::scroll_list;
use super::widgets::{dialog_motion, floating, label};
use crate::app::{App, PalMode};
use crate::commands::{self, pal_data};
use crate::theme::{self, sans};

/// The height of the field, and of a line of the list.
const FIELD: f32 = 48.0;
const LINE: f32 = 34.0;
/// The space between the lines and the edges of the palette.
const EDGE: f32 = 6.0;

pub fn palette(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let Some(pal) = &s.palette else { return el() };
    let Some(d) = pal_data(s, v.dark) else { return el() };
    let cmds = d.mode == PalMode::Commands;
    let field = text_input(&pal.q, sans(15.0, 400.0))
        .key("pal-input")
        .single_line()
        .w_full()
        .color(p.ink)
        .placeholder(if cmds { "Run a command" } else { "Open a note, or type > for commands" }, p.hint)
        .caret(p.ink, p.sel)
        .on_edit(|s: &mut App| s.palette.as_mut().map_or(&mut s.closed_field, |p| &mut p.q))
        .on_input_change(|s: &mut App, tx| {
            if let Some(p) = &mut s.palette {
                p.idx = 0;
            }
            tx.scroll_to_instant("pal-scroll", 0.0, 0.0);
        })
        .on_input_key(on_pal_key);

    let mut list = col().key("pal-items").w_full().px(EDGE).pb(EDGE);
    for (i, it) in d.items.iter().enumerate() {
        let on = i == d.idx;
        let mut t = String::new();
        let mut spans = Vec::new();
        for (seg, hit) in &it.segs {
            let a = t.len();
            t.push_str(seg);
            if *hit {
                spans.push(Span { weight: Some(700.0), ..Span::new(a, t.len()) });
            }
        }
        let action = it.action.clone();
        list = list.child(
            row()
                .key(format!("pal-{i}"))
                .h(LINE)
                .w_full()
                .gap(16.0)
                .px(12.0)
                .center_y()
                .radius(7.0)
                .fill(if on { p.act } else { Color::TRANSPARENT })
                .role("option")
                // The pointer selects a row only when it moves. A list that opens or scrolls under
                // a pointer at rest keeps the row that the keys selected.
                .on_pointer_move_local(move |s: &mut App, _, tx| match &mut s.palette {
                    Some(p) if p.idx != i => p.idx = i,
                    _ => tx.live_only(),
                })
                .on_press_tx(move |s: &mut App, tx| commands::run(s, action.clone(), tx))
                .child(rich(t, spans).font(sans(13.0, 400.0)).color(p.ink).truncate().grow(1.0).shrink().min_w(0.0))
                .child(label(it.sub.clone(), sans(12.0, 400.0), p.hint)),
        );
    }
    if d.items.is_empty() {
        list = list.child(row().h(LINE).px(12.0).center_y().child(label(if cmds { "No command has this name" } else { "No notes yet" }, sans(13.0, 400.0), p.hint)));
    }
    // The list leaves room for the field in a low window.
    let top = (v.vh * 0.12).round();
    let max_h = (v.vh - top - FIELD - 20.0).clamp(80.0, EDGE + 11.0 * LINE);
    let scroller = scroll_list(v, "pal-scroll", max_h, col().scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(20.0).scroll_margin(EDGE).child(list));

    let panel = floating(p, el(), theme::palette_shadows(p)).key("palette-frame").w_full().max_w(560.0).radius(12.0).transition(dialog_motion()).child(
        col()
            .key("palette")
            .w_full()
            .radius(12.0)
            .clip_rounded(12.0)
            .role("dialog")
            .label(if cmds { "Commands" } else { "Quick switcher" })
            .modal_tx(true, |s: &mut App, tx| s.close_palette(tx))
            .child(row().key("pal-head").h(FIELD).w_full().px(EDGE + 12.0).center_y().child(field))
            .child(scroller),
    );
    col()
        .key("pal-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .paint_order(50)
        .fill(p.scrim_palette)
        .items_center()
        .pt(top)
        .px(20.0)
        .pb(20.0)
        .child(panel)
}

fn on_pal_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let dark = s.sys_dark.get();
    let dark = s.is_dark(dark);
    let Some(d) = pal_data(s, dark) else { return false };
    let n = d.items.len().max(1);
    match ev.key {
        Key::Down => {
            if let Some(p) = &mut s.palette {
                p.idx = (d.idx + 1) % n;
                tx.scroll_into_view(format!("pal-{}", p.idx));
            }
            true
        }
        Key::Up => {
            if let Some(p) = &mut s.palette {
                p.idx = (d.idx + n - 1) % n;
                tx.scroll_into_view(format!("pal-{}", p.idx));
            }
            true
        }
        Key::Enter => {
            if let Some(it) = d.items.into_iter().nth(d.idx) {
                commands::run(s, it.action, tx);
            }
            true
        }
        Key::Backspace => {
            let Some(p) = &mut s.palette else { return false };
            if p.q.text.is_empty() && p.mode == PalMode::Commands {
                p.mode = PalMode::Files;
                p.idx = 0;
                return true;
            }
            false
        }
        Key::Escape => {
            s.close_palette(tx);
            true
        }
        _ => false,
    }
}
