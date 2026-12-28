//! The sidebar of a narrow window. It lies over the note, and it closes after a choice, a press
//! beside it or Escape.

use rune::{El, Transition, col, el};

use super::widgets::floating;
use super::{SIDE_W, V, sidebar, titlebar};
use crate::app::App;
use crate::theme;

pub fn drawer(v: V) -> El {
    let p = v.p;
    let panel = floating(p, col(), theme::menu_shadows(p))
        .key("drawer")
        .pin(Some(0.0), Some(0.0), None, Some(0.0))
        .w(SIDE_W)
        .transition(Transition::offset(-12.0, 0.0).combined(Transition::opacity()))
        .role("dialog")
        .label("Sidebar")
        .modal(true, |s: &mut App| s.drawer = false)
        .child(titlebar::left_zone(v, true))
        .child(sidebar::sidebar(v).grow(1.0));
    el().key("drawer-layer").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).paint_order(30).child(panel)
}
