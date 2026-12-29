//! The design's thin scroll bar: a 10-point track over the right edge with a 4-point thumb. It
//! shows while the pointer is over the area or a hand scrolls it, then it fades out. The thumb
//! drags, and a press beside it moves the thumb there. The bar moves through live values, so a
//! scroll builds no view.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use rune::{Color, Cursor, Drag, El, Live, Phase, ScrollPos, Spring, Tx, col, el};

use super::V;
use crate::app::App;

/// The width of the track. It takes the presses.
pub const TRACK: f32 = 10.0;
const THUMB: f32 = 4.0;
/// The thumb never gets shorter than this, however long the content is.
const SHORTEST: f32 = 32.0;
/// The clear space between the thumb and the edges of the area.
const GAP: f32 = 3.0;
/// The bar stays this long after a scroll.
const STAY: Duration = Duration::from_millis(700);

/// The bars of the window's scroll areas, by the key of the area. They keep their place while
/// the view is built again.
#[derive(Default)]
pub struct Bars(RefCell<HashMap<&'static str, Rc<Bar>>>);

impl Bars {
    fn get(&self, key: &'static str) -> Rc<Bar> {
        self.0.borrow_mut().entry(key).or_insert_with(|| Rc::new(Bar::new())).clone()
    }
}

struct Bar {
    at: Cell<ScrollPos>,
    /// The pointer is over the area, and over the track.
    over: Cell<bool>,
    on_track: Cell<bool>,
    /// Where a press holds the thumb, in points below its top.
    grab: Cell<Option<f32>>,
    /// The thumb's colour at rest, and under the pointer.
    colors: Cell<[Color; 2]>,
    track: Live<[f32; 4]>,
    thumb: Live<[f32; 4]>,
    fill: Live<Color>,
    opacity: Live<f32>,
}

/// The thumb on a track `len` points long: its top and its length. None when all of the
/// content shows, or when the area is too short for a bar.
fn thumb(at: ScrollPos, len: f32) -> Option<(f32, f32)> {
    let (shown, max) = (at.viewport[1], at.max[1]);
    if max <= 0.5 || len < SHORTEST {
        return None;
    }
    let h = (len * shown / (shown + max)).clamp(SHORTEST, len);
    Some(((len - h) * (at.offset[1] / max).clamp(0.0, 1.0), h))
}

/// The scroll offset that puts the top of the thumb at `top`.
fn offset_for(at: ScrollPos, len: f32, top: f32) -> f32 {
    let Some((_, h)) = thumb(at, len) else { return at.offset[1] };
    let travel = len - h;
    if travel <= 0.0 { 0.0 } else { (top / travel).clamp(0.0, 1.0) * at.max[1] }
}

impl Bar {
    fn new() -> Self {
        Bar {
            at: Cell::new(ScrollPos::default()),
            over: Cell::new(false),
            on_track: Cell::new(false),
            grab: Cell::new(None),
            colors: Cell::new([Color::TRANSPARENT; 2]),
            track: Live::new([0.0; 4]),
            thumb: Live::new([0.0; 4]),
            fill: Live::new(Color::TRANSPARENT),
            opacity: Live::new(0.0),
        }
    }

    fn track_len(&self) -> f32 {
        self.at.get().drawn[1] - 2.0 * GAP
    }

    /// Follows the viewport to `at`, in the frame that scrolls it.
    fn follow(&self, at: ScrollPos) {
        self.at.set(at);
        let len = self.track_len();
        let Some((top, h)) = thumb(at, len) else {
            self.track.snap([0.0; 4]);
            self.thumb.snap([0.0; 4]);
            return;
        };
        self.track.snap([at.drawn[0] - TRACK, GAP, TRACK, len]);
        self.thumb.snap([TRACK - GAP - THUMB, top, THUMB, h]);
        let (by_hand, ..) = rune::scroll_watch_state();
        if by_hand && !self.held() {
            self.opacity.pulse(1.0, 0.0, STAY);
        }
    }

    /// The pointer or a press keeps the bar up.
    fn held(&self) -> bool {
        self.over.get() || self.grab.get().is_some()
    }

    fn show(&self) {
        let [rest, near] = self.colors.get();
        self.fill.set(if self.on_track.get() || self.grab.get().is_some() { near } else { rest });
        self.opacity.set(if self.held() { 1.0 } else { 0.0 });
    }

    /// The thumb drags from where the press caught it. A press beside the thumb moves the
    /// middle of the thumb there first.
    fn drag(&self, key: &'static str, d: &Drag, tx: &mut Tx) {
        tx.live_only();
        let at = self.at.get();
        let len = self.track_len();
        if d.phase == Phase::Up {
            self.grab.set(None);
            self.show();
            return;
        }
        let Some((top, h)) = thumb(at, len) else { return };
        if d.phase == Phase::Down {
            self.grab.set(Some(if (top..=top + h).contains(&d.y) { d.y - top } else { h / 2.0 }));
            self.show();
        }
        if let Some(grab) = self.grab.get() {
            tx.scroll_to_instant(key, at.offset[0], offset_for(at, len, d.y - grab));
        }
    }
}

/// `viewport`, a vertical scroll viewport, with the scroll bar over its right edge. `key` is
/// the viewport's key. The result fills the space that its parent leaves.
pub fn scroll_area(v: V, key: &'static str, viewport: El) -> El {
    area(v, key, viewport.grow(1.0)).grow(1.0)
}

/// `scroll_area` without the bar. The keys are the same, so the viewport stays one element and
/// keeps its place when the bar comes and goes.
pub fn bare_area(key: &'static str, viewport: El) -> El {
    col().key(format!("{key}-area")).w_full().min_w(0.0).min_h(0.0).grow(1.0).child(viewport.key(key).grow(1.0).w_full().min_h(0.0))
}

/// `scroll_area` for a list that is as tall as its rows, up to `max_h` points.
pub fn scroll_list(v: V, key: &'static str, max_h: f32, viewport: El) -> El {
    area(v, key, viewport.shrink()).max_h(max_h)
}

fn area(v: V, key: &'static str, viewport: El) -> El {
    let p = v.p;
    let bar = v.s.bars.get(key);
    let (rest, near) = if p.dark { (0.30, 0.55) } else { (0.32, 0.60) };
    bar.colors.set([p.mute.alpha(rest), p.mute.alpha(near)]);
    bar.fill.set(bar.colors.get()[usize::from(bar.on_track.get() || bar.grab.get().is_some())]);
    let (follows, area, track, drags) = (bar.clone(), bar.clone(), bar.clone(), bar.clone());
    let fade = Spring::new(0.15, 0.0);
    col()
        .key(format!("{key}-area"))
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
        .on_hover_change(move |_: &mut App, inside, tx| {
            tx.live_only();
            area.over.set(inside);
            area.show();
        })
        .child(viewport.key(key).w_full().min_h(0.0).on_scroll_offset(move |at| follows.follow(at)))
        .child(
            el().key("scroll-bar")
                .absolute(0.0, 0.0)
                .live_rect(&bar.track)
                .live_opacity(bar.opacity.smooth(fade).rest(Spring::new(0.3, 0.0)))
                .cursor(Cursor::Default)
                .preserve_focus_on_press(true)
                .on_hover_change(move |_: &mut App, inside, tx| {
                    tx.live_only();
                    track.on_track.set(inside);
                    track.show();
                })
                .on_drag(move |_: &mut App, d, tx| drags.drag(key, d, tx))
                // The area under it scrolls for assistive technology already.
                .a11y_hidden()
                .child(el().key("thumb").absolute(0.0, 0.0).live_rect(&bar.thumb).radius(THUMB / 2.0).live_fill(bar.fill.smooth(fade))),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(offset: f32, max: f32, shown: f32) -> ScrollPos {
        let mut p = ScrollPos::default();
        (p.offset, p.max, p.viewport, p.drawn) = ([0.0, offset], [0.0, max], [200.0, shown], [200.0, shown]);
        p
    }

    #[test]
    fn the_thumb_runs_from_end_to_end() {
        // 400 points show of 1,600, so the thumb takes a quarter of the track.
        assert_eq!(thumb(at(0.0, 1200.0, 400.0), 400.0), Some((0.0, 100.0)));
        assert_eq!(thumb(at(1200.0, 1200.0, 400.0), 400.0), Some((300.0, 100.0)));
        assert_eq!(thumb(at(600.0, 1200.0, 400.0), 400.0), Some((150.0, 100.0)));
        // Past either end, as a rubber band scrolls, the thumb stays on the track.
        assert_eq!(thumb(at(-50.0, 1200.0, 400.0), 400.0), Some((0.0, 100.0)));
        // Content of any length leaves a thumb that a pointer can hold.
        assert_eq!(thumb(at(0.0, 1e6, 400.0), 400.0), Some((0.0, SHORTEST)));
    }

    #[test]
    fn no_bar_shows_when_everything_fits() {
        assert_eq!(thumb(at(0.0, 0.0, 400.0), 400.0), None);
        assert_eq!(thumb(at(0.0, 900.0, 20.0), 20.0), None);
        assert_eq!(offset_for(at(0.0, 0.0, 400.0), 400.0, 90.0), 0.0);
    }

    #[test]
    fn a_drag_scrolls_to_the_place_of_the_thumb() {
        let a = at(0.0, 1200.0, 400.0);
        for want in [0.0, 150.0, 733.0, 1200.0] {
            let (top, _) = thumb(at(want, 1200.0, 400.0), 400.0).unwrap();
            assert!((offset_for(a, 400.0, top) - want).abs() < 0.01, "{want}");
        }
        assert_eq!(offset_for(a, 400.0, -80.0), 0.0);
        assert_eq!(offset_for(a, 400.0, 9999.0), 1200.0);
    }
}
