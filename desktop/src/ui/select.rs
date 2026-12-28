//! A choice from a list: a button that shows the value, and a menu with all of the values.

use std::rc::Rc;

use rune::text::content_widths;
use rune::{Align, El, Family, ScrollSpec, Side, Tx, col, el, icon, row, text};

use super::scroll_bar::scroll_list;
use super::widgets::{CHECK, CHEVRON_DOWN, CONTROL, menu_box, menu_panel};
use super::{V, settings};
use crate::app::App;
use crate::theme::{Pal, sans};

/// One value of a list.
pub struct Choice {
    pub value: String,
    pub words: String,
    /// The colours to show before the words, for a theme.
    pub theme: Option<&'static Pal>,
    /// The typeface that the words are set in, for a font.
    pub family: Option<Family>,
}

impl Choice {
    pub fn new(value: impl Into<String>, words: impl Into<String>) -> Choice {
        Choice { value: value.into(), words: words.into(), theme: None, family: None }
    }
}

/// A list, the value that is on, and what a choice does.
pub struct Pick {
    /// What the list is for, in words.
    pub of: &'static str,
    pub choices: Vec<Choice>,
    pub value: String,
    pub run: Rc<dyn Fn(&mut App, &str, &mut Tx)>,
}

/// The widest that the words of a choice get.
const WORDS_MAX: f32 = 240.0;
/// The tallest that a list gets before it scrolls.
const LIST_MAX: f32 = 312.0;

/// A theme in small: its page with a dot of its accent.
fn sample(p: &Pal, theme: &Pal) -> El {
    row().key("sample").size(16.0, 16.0).center().radius(4.0).fill(theme.bg).border(1.0, p.ring).border_layout().child(el().size(6.0, 6.0).radius(3.0).fill(theme.acc))
}

fn words(p: &Pal, c: &Choice) -> El {
    let style = sans(13.0, 400.0);
    text(c.words.clone()).font(c.family.map_or(style, |f| style.family(f))).color(p.ink).truncate().shrink().min_w(0.0)
}

/// The button of the list `key`. Its arrow stands on the right edge of the page.
pub fn select(v: V, key: &str) -> El {
    let p = v.p;
    let Some(pick) = settings::pick(v, key) else { return el() };
    let on = pick.choices.iter().find(|c| c.value == pick.value);
    let open = v.s.picking.as_deref() == Some(key);
    let id = key.to_string();
    let mut b = row()
        .key(key.to_string())
        .h(CONTROL)
        .px(8.0)
        .mr(-8.0)
        .gap(8.0)
        .shrink()
        .min_w(0.0)
        .center_y()
        .radius(6.0)
        .hover(p.hover)
        .press(p.act)
        .hover_group()
        .role("combobox")
        .expanded(open)
        .label(format!("{}: {}", pick.of, on.map_or("", |c| &c.words)))
        .on_press(move |s: &mut App| s.picking = Some(id.clone()));
    if open {
        b = b.fill(p.act);
    }
    if let Some(c) = on {
        if let Some(t) = c.theme {
            b = b.child(sample(p, t));
        }
        b = b.child(words(p, c).max_w(WORDS_MAX));
    }
    b.child(icon(&CHEVRON_DOWN, 10.0).color(p.mute).group_color(p.ink))
}

/// The list that is open, under its button. It belongs at the end of the window's view, after
/// the page with the button.
pub fn menu(v: V) -> Option<El> {
    let p = v.p;
    let key = v.s.picking.as_deref()?;
    let pick = settings::pick(v, key)?;
    let style = sans(13.0, 400.0);
    let widest = pick.choices.iter().map(|c| content_widths(&c.words, &[], c.family.map_or(style, |f| style.family(f))).1).fold(0.0, f32::max);
    let samples = pick.choices.iter().any(|c| c.theme.is_some());
    // The space around the words: the list, its line, the sample and the tick.
    let w = (widest.min(WORDS_MAX) + 10.0 + 20.0 + 28.0 + if samples { 24.0 } else { 0.0 }).ceil().max(160.0);
    let mut list = col().key("pick-list").w_full();
    for (i, c) in pick.choices.iter().enumerate() {
        let on = c.value == pick.value;
        let (value, run) = (c.value.clone(), pick.run.clone());
        let mut line = menu_box(p, format!("pick-{i}")).role("option").label(c.words.clone()).checked(on).focus_selected(on).gap(8.0).on_press_tx(move |s: &mut App, tx| {
            s.picking = None;
            run(s, &value, tx);
        });
        if on {
            line = line.autofocus();
        }
        if let Some(t) = c.theme {
            line = line.child(sample(p, t));
        }
        line = line.child(words(p, c).grow(1.0));
        if on {
            line = line.child(icon(&CHECK, 10.0).color(p.ink));
        }
        list = list.child(line);
    }
    let panel = menu_panel(p, "pick-menu", w)
        .role("listbox")
        .anchored_fit(key, Side::Bottom, Align::End, 4.0)
        .modal(true, |s: &mut App| s.picking = None)
        .child(scroll_list(v, "pick-scroll", LIST_MAX, col().scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(16.0).child(list)));
    Some(el().key("pick-layer").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).paint_order(45).child(panel))
}
