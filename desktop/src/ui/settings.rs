//! The settings sheet. It is built as the window is: its name over a list of pages, and the
//! open page beside the list. Each line of a page has its name at the left and its control at
//! the right.

use std::rc::Rc;

use rune::{El, ScrollSpec, col, el, row, text};

use super::scroll_bar::scroll_area;
use super::select::{Choice, Pick, select};
use super::widgets::{CLOSE, CONTROL, MINUS, PLUS, SEG_PAD, dialog_motion, icon_button, label, quiet_button, seg, segmented, shadows, switch};
use super::{ROW_H, V, settings_mcp, settings_sync};
use crate::app::{App, SECS, Sec};
use crate::keys::{k, mod_click};
use crate::theme::{self, EDITOR_FONTS, sans};

/// The size of the sheet in a window with room for it, and the least space around it.
const W: f32 = 720.0;
const H: f32 = 576.0;
const AROUND: f32 = 24.0;
/// The height of the band with the name of the sheet.
const HEAD: f32 = 58.0;
/// The space over and under a line.
const LINE_PAD: f32 = 4.0;
/// The space between two groups of lines.
const GROUP: f32 = 22.0;
/// The room at the left of a page for a ring or a fill that stands out from the edge of a line.
/// The scroll area cuts off what goes further.
const BLEED: f32 = 14.0;

pub fn settings(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let edge = gutter(v);
    let head = row()
        .key("set-head")
        .h(HEAD)
        .w_full()
        .pl(edge)
        // The cross stands on the right edge of the page.
        .pr(edge - 9.0)
        .center_y()
        .justify_between()
        .child(label("Settings", sans(13.0, 600.0), p.ink))
        .child(icon_button(p, "set-close", &CLOSE, 10.0, "Close").help_keys(["Esc"]).on_press(|s: &mut App| s.settings_open = false));

    let mut nav = col().key("set-nav").w(nav_width(v) - BLEED).h_full().role("tablist");
    for (id, name) in SECS {
        let on = s.set_sec == id;
        let mut tab = row()
            .key(format!("nav-{name}"))
            .h(ROW_H)
            .ml(edge - 10.0)
            .mr(edge - 10.0 - BLEED)
            .px(10.0)
            .center_y()
            .radius(6.0)
            .hover(p.hover)
            .press(p.act)
            .hover_group()
            .role("tab")
            .label(name)
            .on_press_tx(move |s: &mut App, tx| {
                s.set_sec = id;
                // The pages share one scroll area. Each one starts at its top.
                tx.scroll_to_instant("set-scroll", 0.0, 0.0);
            })
            .child(label(name, sans(13.0, if on { 500.0 } else { 400.0 }), if on { p.ink } else { p.mute }).group_color(p.ink));
        // The name of the open page takes the focus, so no text field shows a caret unasked.
        if on {
            tab = tab.focusable(true).autofocus();
        }
        nav = nav.child(tab);
    }

    let title = SECS.iter().find(|x| x.0 == s.set_sec).map_or("", |x| x.1);
    let page = match s.set_sec {
        Sec::Appearance => appearance(v),
        Sec::Editor => editor(v),
        Sec::Files => files(v),
        Sec::Sync => settings_sync::sync(v),
        Sec::Mcp => settings_mcp::mcp(v),
        Sec::Keys => keys(v),
    };
    // The first line stands beside the first name of the list.
    let page = col().key(format!("set-body-{title}")).w_full().pl(BLEED).pr(edge).pb(28.0).mt(-LINE_PAD - 1.0).child(page);
    let content = col().key("set-content").grow(1.0).min_w(0.0).h_full().label(title).child(scroll_area(
        v,
        "set-scroll",
        col().scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0).scroll_margin(24.0).child(page),
    ));

    // The shadow sits on an outer box: a rounded clip would cut it off.
    let sheet = shadows(el(), theme::settings_shadows(p))
        .key("settings-frame")
        .w_full()
        .max_w(W)
        .h(H.min(v.vh - 2.0 * AROUND))
        .radius(12.0)
        .fill(p.bg)
        .transition(dialog_motion())
        .child(
            col()
                .key("settings")
                .w_full()
                .h_full()
                .radius(12.0)
                .clip_rounded(12.0)
                .role("dialog")
                .label("Settings")
                .modal(true, |s: &mut App| s.settings_open = false)
                .child(head)
                .child(row().key("set-main").grow(1.0).min_h(0.0).w_full().child(nav).child(content)),
        );
    col()
        .key("set-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .paint_order(40)
        .fill(p.scrim_settings)
        .padding(AROUND)
        .center()
        .child(sheet)
}

/// Whether the window is so narrow that the list of pages and the margins get smaller.
fn compact(v: V) -> bool {
    v.vw < W + 2.0 * AROUND
}

fn nav_width(v: V) -> f32 {
    if compact(v) { 140.0 } else { 188.0 }
}

/// The space at the sides of the sheet.
fn gutter(v: V) -> f32 {
    if compact(v) { 20.0 } else { 28.0 }
}

/// The width of a page.
pub fn body_width(v: V) -> f32 {
    (v.vw - 2.0 * AROUND).min(W) - nav_width(v) - gutter(v)
}

/// Whether a wide control goes under its name, because the page has no room for both in a row.
pub fn stacked(v: V) -> bool {
    body_width(v) < 400.0
}

/// The name of a line, with a note under it when the name does not say enough.
fn name(v: V, title: &str, note: Option<&str>) -> El {
    let c = col().key("text").min_w(0.0).child(row().min_h(CONTROL).center_y().child(text(title).font(sans(13.0, 400.0).lh(18.0)).color(v.p.ink).wrap()));
    match note {
        Some(n) => c.child(note_text(v, n)),
        None => c,
    }
}

/// The small text under the name of a line.
pub fn note_text(v: V, words: &str) -> El {
    text(crate::md::pretty(words)).font(sans(12.0, 400.0).lh(17.0)).color(v.p.mute).wrap().w_full().mt(-4.0).pb(4.0)
}

/// A line of a page: its name at the left and its control at the right.
pub fn line(v: V, key: &str, title: &str, note: Option<&str>, control: El) -> El {
    row()
        .key(key)
        .w_full()
        .py(LINE_PAD)
        .gap(24.0)
        .items_start()
        .child(name(v, title, note).grow(1.0).shrink())
        .child(row().key("control").min_h(CONTROL).shrink().min_w(0.0).center_y().child(control))
}

/// `line` for a wide control. In a narrow window the control goes under the name.
pub fn line_wide(v: V, key: &str, title: &str, note: Option<&str>, control: El) -> El {
    if stacked(v) { block(v, key, title, note, control) } else { line(v, key, title, note, control) }
}

/// `line_wide` for a segmented control. Under its name, the first word starts at the left edge.
pub fn line_seg(v: V, key: &str, title: &str, note: Option<&str>, control: El) -> El {
    line_wide(v, key, title, note, if stacked(v) { control.ml(-SEG_PAD) } else { control })
}

/// A name over its own content, which takes the whole width.
pub fn block(v: V, key: &str, title: &str, note: Option<&str>, content: El) -> El {
    col().key(key).w_full().py(LINE_PAD).child(name(v, title, note)).child(row().key("content").w_full().child(content.shrink().min_w(0.0)))
}

/// The lines of a page, in groups with space between them.
pub fn page(key: &str, groups: Vec<Vec<El>>) -> El {
    let mut c = col().key(key).w_full();
    for (i, lines) in groups.into_iter().filter(|g| !g.is_empty()).enumerate() {
        c = c.child(col().key(format!("group-{i}")).w_full().mt(if i == 0 { 0.0 } else { GROUP }).children(lines));
    }
    c
}

/// The list behind a select, by the key of its button.
pub fn pick(v: V, key: &str) -> Option<Pick> {
    let set = v.s.settings();
    Some(match key {
        "pick-light" => themes(v, false),
        "pick-dark" => themes(v, true),
        "pick-font" => Pick {
            of: "Font",
            choices: EDITOR_FONTS.iter().map(|f| Choice { family: Some(f.family), ..Choice::new(f.id, f.label) }).collect(),
            value: theme::editor_font(&set.font).id.into(),
            run: Rc::new(|s, id, tx| {
                s.settings_mut().font = id.into();
                tx.set_font_families("Instrument Sans", theme::editor_font(id).name);
            }),
        },
        "pick-new-in" => {
            let folders = v.s.folder_list();
            // The folder can be gone. New notes go in the root then.
            let value = Some(set.new_folder.clone()).filter(|f| folders.contains(f)).unwrap_or_default();
            let mut choices = vec![Choice::new("", "Folder root")];
            choices.extend(folders.into_iter().map(|f| Choice::new(f.clone(), f)));
            Pick { of: "New notes go in", choices, value, run: Rc::new(|s, f, _| s.settings_mut().new_folder = f.into()) }
        }
        _ => settings_sync::pick(v, key)?,
    })
}

/// The themes for light or dark mode.
fn themes(v: V, dark: bool) -> Pick {
    let accent = &v.s.settings().accent;
    let choice = |id: &'static str, name: &'static str| Choice { theme: Some(theme::themed(id, dark, accent)), ..Choice::new(id, name) };
    let mut choices: Vec<Choice> = theme::THEMES.iter().filter(|t| t.dark == dark).map(|t| choice(t.id, t.name)).collect();
    if theme::omarchy().is_some() {
        choices.push(choice("omarchy", "Omarchy"));
    }
    Pick {
        of: if dark { "Dark theme" } else { "Light theme" },
        choices,
        value: v.s.theme_id(dark),
        run: Rc::new(move |s, id, _| {
            let set = s.settings_mut();
            if dark {
                set.dark_theme = Some(id.into());
            } else {
                set.light_theme = Some(id.into());
            }
            // A pick for the other mode switches to that mode, so the change shows.
            if set.theme != "system" {
                set.theme = if dark { "dark".into() } else { "light".into() };
            }
        }),
    }
}

fn appearance(v: V) -> El {
    let p = v.p;
    let set = v.s.settings();
    let mode = |id: &'static str, l: &str| seg(l, set.theme == id, move |s, _| s.set_theme(id));
    let font = |id: &'static str, l: &str| seg(l, set.preview_font == id, move |s, _| s.settings_mut().preview_font = id.into());
    page(
        "appearance",
        vec![
            vec![
                line_seg(v, "theme", "Mode", None, segmented(p, "theme-seg", vec![mode("light", "Light"), mode("dark", "Dark"), mode("system", "Match system")])),
                line(v, "light-theme", "Light theme", None, select(v, "pick-light")),
                line(v, "dark-theme", "Dark theme", None, select(v, "pick-dark")),
                line_wide(v, "accent", "Accent colour", None, accents(v)),
            ],
            vec![line(v, "prev-font", "Preview font", None, segmented(p, "prev-seg", vec![font("serif", "Serif"), font("sans", "Sans")]))],
        ],
    )
}

/// The accent: the theme's own, a set of swatches, or any `#rrggbb` value.
fn accents(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let current = s.settings().accent.trim().to_lowercase();
    let mut dots = row().key("swatches").h(CONTROL).gap(8.0).center_y().role("radiogroup");
    for &(hex, name) in theme::ACCENTS {
        let on = current == hex;
        let color = if hex.is_empty() { theme::theme_pal(&s.theme_id(v.dark), v.dark).acc } else { theme::hex(hex) };
        let mut dot = el()
            .key(format!("accent-{}", if hex.is_empty() { "theme".to_string() } else { name.to_lowercase() }))
            .size(16.0, 16.0)
            .radius(8.0)
            .fill(color)
            .role("radio")
            .checked(on)
            .label(name)
            .help(name)
            .on_press(move |s: &mut App| {
                s.settings_mut().accent = hex.to_string();
                if let Some(e) = s.fields.get_mut("accent-hex") {
                    e.replace_text(hex.to_string());
                    e.set_selection(hex.len(), hex.len());
                }
            });
        if on {
            let ring = |spread, color| rune::Shadow { x: 0.0, y: 0.0, blur: 0.0, spread, color, inset: false };
            dot = dot.box_shadow(ring(3.5, p.ink)).box_shadow(ring(2.0, p.bg));
        }
        dots = dots.child(dot);
    }
    let typed = s.fields.get("accent-hex").map_or_else(|| current.clone(), |e| e.text.clone());
    let bad = !typed.trim().is_empty() && theme::parse_accent(&typed).is_none();
    let field = settings_sync::text_box(v, "accent-hex", "Accent colour", current, "#7a4fba", false, bad, |s, t| {
        let t = t.trim().to_lowercase();
        if t.is_empty() {
            s.settings_mut().accent = String::new();
        } else if theme::parse_accent(&t).is_some() {
            s.settings_mut().accent = if t.starts_with('#') { t } else { format!("#{t}") };
        }
    });
    row().key("accents").gap(12.0).center_y().flex_wrap().child(dots).child(el().w(84.0).child(field))
}

fn editor(v: V) -> El {
    let p = v.p;
    let set = v.s.settings();
    let step = |key: &str, glyph, words: &str, d: i32| {
        icon_button(p, key, glyph, 11.0, words).on_press(move |s: &mut App| {
            let n = (s.settings().size as i32 + d).clamp(12, 24) as u32;
            s.settings_mut().size = n;
        })
    };
    let size = row()
        .key("size-ctl")
        .mr(-8.0)
        .center_y()
        .child(step("size-down", &MINUS, "Smaller", -1))
        .child(row().key("size-label").w(28.0).justify_center().child(label(set.size.to_string(), sans(13.0, 400.0).features("'tnum' 1"), p.ink)))
        .child(step("size-up", &PLUS, "Larger", 1));
    let width = |id: &'static str, l: &str| seg(l, set.width == id, move |s, _| s.settings_mut().width = id.into());
    type Get = fn(&crate::store::Settings) -> bool;
    type Set = fn(&mut crate::store::Settings);
    let toggle = |key: &str, words: &str, get: Get, flip: Set| line(v, key, words, None, switch(p, &format!("{key}-switch"), get(set), words, move |s, _| flip(s.settings_mut())));
    let mut writing = vec![toggle("toolbar", "Format buttons under the note", |s| s.toolbar, |s| s.toolbar = !s.toolbar)];
    // The framework has no spell checker on Linux.
    if !cfg!(target_os = "linux") {
        writing.push(toggle("spell", "Spell check", |s| s.spellcheck, |s| s.spellcheck = !s.spellcheck));
    }
    writing.push(toggle("lists", "Enter continues a list", |s| s.continue_lists, |s| s.continue_lists = !s.continue_lists));
    page(
        "editor-set",
        vec![
            vec![
                line(v, "font", "Font", None, select(v, "pick-font")),
                line(v, "size", "Font size", None, size),
                line_seg(v, "width", "Line width", None, segmented(p, "width-seg", vec![width("readable", "Readable"), width("full", "Full width")])),
            ],
            writing,
            vec![
                toggle("dim", "Focus mode dims the other paragraphs", |s| s.dim_focus, |s| s.dim_focus = !s.dim_focus),
                toggle("typewriter", "Focus mode centres the current line", |s| s.typewriter, |s| s.typewriter = !s.typewriter),
            ],
        ],
    )
}

fn files(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let path = s.vault.as_ref().map_or(String::new(), |x| crate::store::tilde(&x.path));
    page(
        "files-set",
        vec![
            vec![
                line(v, "location", "Folder", Some(&path), quiet_button(p, "switch", "Switch folder…", |s, tx| s.go_welcome(tx))),
                line(v, "new-in", "New notes go in", None, select(v, "pick-new-in")),
                line(
                    v,
                    "links",
                    "Update links when you rename a note",
                    None,
                    switch(p, "links-switch", s.settings().update_links, "Update links when you rename a note", |s, _| {
                        let u = s.settings().update_links;
                        s.settings_mut().update_links = !u;
                    }),
                ),
            ],
            vec![updates(v), line(v, "sample", "Sample notes", Some("Restore puts Field Notes back as it was at the start."), quiet_button(p, "restore", "Restore", |s, tx| s.reset_sample(tx)))],
        ],
    )
}

/// The update check: the version, "Check now" and the switch.
fn updates(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let mut note = format!("This is version {}. Quire asks GitHub when it starts and every 6 hours.", crate::update::CURRENT);
    if let Some(m) = &s.update.message {
        note = format!("{note} {m}");
    }
    let now = if s.update.checking() { "Checking…" } else { "Check now" };
    let control = row()
        .key("update-controls")
        .gap(14.0)
        .center_y()
        .child(quiet_button(p, "check-now", now, |s, _| s.check_updates_now()))
        .child(switch(p, "updates-switch", s.settings().check_updates, "Check for updates", |s, _| {
            let u = s.settings().check_updates;
            s.settings_mut().check_updates = !u;
        }));
    line_wide(v, "updates", "Check for updates", Some(&note), control)
}

/// Every shortcut, in the order you meet them: the notes, the view, the writing.
fn keys(v: V) -> El {
    let p = v.p;
    type Row = (&'static str, &'static [&'static str]);
    const NOTES: &[Row] = &[
        ("Quick switcher", &["Mod", "O"]),
        ("Command palette", &["Mod", "P"]),
        ("New note", &["Mod", "N"]),
        ("Search all notes", &["Mod", "Shift", "F"]),
    ];
    const VIEW: &[Row] = &[
        ("Source or preview", &["Mod", "E"]),
        ("Focus mode", &["Mod", "."]),
        ("Sidebar", &["Mod", "\\"]),
        ("Settings", &["Mod", ","]),
    ];
    const WRITING: &[Row] = &[("Bold", &["Mod", "B"]), ("Italic", &["Mod", "I"]), ("Link", &["Mod", "K"]), ("Insert an image", &["Mod", "Shift", "I"])];
    let line = |words: &str, keys: String| {
        row().key(format!("key-{words}")).h(ROW_H).w_full().gap(16.0).center_y().justify_between().child(label(words, sans(13.0, 400.0), p.ink)).child(label(keys, sans(13.0, 400.0), p.mute))
    };
    let lines = |rows: &[Row]| rows.iter().map(|(words, keys)| line(words, k(keys))).collect::<Vec<_>>();
    let (mut notes, mut view) = (lines(NOTES), lines(VIEW));
    notes.push(line("Follow a [[link]]", mod_click()));
    if !cfg!(target_os = "macos") {
        view.push(line("Quit", k(&["Mod", "Q"])));
    }
    page("keys", vec![notes, view, lines(WRITING)]).pt(LINE_PAD + 1.0)
}
