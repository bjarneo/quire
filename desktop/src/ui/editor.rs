//! The editor body: sidebar, the sheet with the note, the outline and the status bar.
//!
//! Source mode works as the design does: highlighted lines draw underneath, and a text field
//! with transparent text lies over them and takes the typing. Both lay out the same text in the
//! same font at the same width, so the caret and selection land on the drawn glyphs.

use rune::{Color, El, Key, KeyEvent, ScrollSpec, Span, TextEdit, TextStyle, Tx, col, el, rich, row, text, text_input};

use super::scroll_bar::{TRACK, scroll_area};
use super::widgets::label;
use super::{V, outline, preview, sidebar};
use crate::app::{App, Mode};
use crate::keys::k;
use crate::md::{self, Tok};
use crate::theme::{self, Pal, mono, sans};

pub fn body(v: V) -> El {
    let p = v.p;
    let focus = v.focus();
    let left = v.left_visible();
    // Under an active first tab the corner is square, so the tab's left border runs straight
    // down into the sheet's.
    let first = v.s.tabs.iter().find(|t| v.s.files().contains_key(*t));
    let round = left && (focus || first.is_none() || first != v.s.active.as_ref());
    let corner = if round { [10.0, 0.0, 0.0, 0.0] } else { [0.0; 4] };
    let mut sheet = col().key("sheet").grow(1.0).min_w(0.0).min_h(0.0).fill(p.bg).clip_corners(corner).corners(corner);
    if v.has_doc() {
        // Image files dropped on the note link at the caret. Wayland gives no file drops yet,
        // so there a copied file or image goes in with paste.
        sheet = sheet
            .on_drop_files(|s: &mut App, files, tx| {
                s.drop_over = false;
                s.insert_images(files, tx);
            })
            .accepts_extensions(&md::IMAGE_EXT)
            .on_drop_hover(|s: &mut App, over, _| s.drop_over = over);
        if v.s.drop_over {
            sheet = sheet.box_shadow(rune::Shadow { x: 0.0, y: 0.0, blur: 0.0, spread: 2.0, color: p.acc, inset: true });
        }
    }
    let top = if focus { 0.0 } else { 1.0 };
    let side = if left { 1.0 } else { 0.0 };
    if top + side > 0.0 {
        sheet = sheet.border_sides([top, 0.0, 0.0, side], p.line).border_layout();
    }
    let mut area = col().key("doc-area").grow(1.0).min_w(0.0).min_h(0.0).h_full().child(doc_scroll(v));
    if shows_toolbar(v) {
        area = area.child(bottom_veil(p, "toolbar-veil", TOOLBAR_BOTTOM + TOOLBAR_H + 6.0, 44.0)).child(toolbar_dock(v));
    }
    let mut inner = row().key("sheet-row").grow(1.0).min_h(0.0).w_full().child(area);
    if v.right_visible() {
        inner = inner.child(outline::outline(v));
    }
    sheet = sheet.child(inner);
    if v.has_doc() && !focus {
        sheet = sheet.child(outline::status(v));
    }
    if focus {
        sheet = sheet.child(bottom_veil(p, "focus-veil", 34.0, 56.0)).child(focus_hint(v));
    }
    let mut r = row().key("body").grow(1.0).min_h(0.0).w_full();
    if left {
        r = r.child(sidebar::sidebar(v));
    }
    r.child(sheet)
}

/// The editor font at the configured size, with the design's 1.75 line height.
pub fn ed_style(v: V) -> TextStyle {
    let set = v.s.settings();
    let size = set.size as f32;
    TextStyle::new(size, 400.0).family(theme::editor_font(&set.font).family).lh(size * 1.75).features("'liga' 0, 'clig' 0, 'calt' 0")
}

fn clamp(lo: f32, x: f32, hi: f32) -> f32 {
    x.max(lo).min(hi)
}

fn doc_scroll(v: V) -> El {
    let s = v.s;
    let focus = v.focus();
    let mut content = col().key("doc-content").w_full().items_center();
    if v.has_doc() {
        let size = s.settings().size as f32;
        let pad_x = if focus { clamp(20.0, v.vw * 0.06, 64.0) } else { clamp(20.0, v.vw * 0.05, 56.0) };
        let (pad_t, pad_b) = if focus { (v.vh * 0.16, v.vh * 0.48) } else { (34.0, v.vh * 0.38) };
        let ch = if focus { 68.0 } else { 72.0 };
        let mut column = col()
            .key("doc-col")
            .w_full()
            .pt(pad_t)
            .pb(pad_b)
            .px(pad_x)
            .on_press_tx(|s: &mut App, tx| {
                // A click below the text puts the caret at the end, as the design's column does.
                if s.mode == Mode::Source {
                    let e = s.cur_edit();
                    let n = e.text.len();
                    e.set_selection(n, n);
                    s.focus_editor(tx);
                }
            });
        if s.settings().width == "readable" {
            column = column.max_w(size * 0.6 * ch + 2.0 * pad_x);
        }
        if !focus {
            column = column.child(crumb(v));
        }
        let locked = s.active.as_deref().is_some_and(|a| s.note_locked(a));
        column = column.child(if locked {
            super::lock::panel(v)
        } else if s.mode == Mode::Source {
            source(v)
        } else {
            preview::preview(v)
        });
        content = content.child(column);
    } else if s.files().is_empty() {
        content = content.min_h(v.vh - 42.0 - 1.0).justify_center().padding(40.0).child(empty_vault(v));
    } else {
        content = content.min_h(v.vh - 42.0 - 1.0).justify_center().padding(40.0).child(no_tab(v));
    }
    // A scroll viewport is a column: in a row its content would stretch to the viewport's
    // height and leave nothing to scroll.
    let mut scroll = col().min_w(0.0).scroll(ScrollSpec { stick_bottom: false });
    if shows_toolbar(v) {
        // The caret stays above the toolbar and its veil while you type.
        scroll = scroll.scroll_margin(TOOLBAR_BOTTOM + TOOLBAR_H + 24.0);
    }
    let scroll = scroll.child(content);
    // Focus mode is the note alone, without a scroll bar.
    if focus { scroll.key("doc-scroll").grow(1.0).min_h(0.0).w_full() } else { scroll_area(v, "doc-scroll", scroll) }
}

/// The page colour over the bottom of the note: solid for `solid` points, then clear over the
/// next `fade` points. The note scrolls under it and fades out before it reaches the toolbar or
/// the hint, so no half line of text shows beside them. It takes no presses.
fn bottom_veil(p: &Pal, key: &str, solid: f32, fade: f32) -> El {
    let h = solid + fade;
    // An ease in and out, in five steps. A straight ramp shows its two ends as edges.
    let ramp = [(0.0, 1.0), (0.25, 0.86), (0.5, 0.5), (0.75, 0.14), (1.0, 0.0)];
    let stops: Vec<(f32, Color)> = std::iter::once((0.0, p.bg)).chain(ramp.map(|(t, a)| ((solid + t * fade) / h, p.bg.alpha(a)))).collect();
    // The scroll bar beside it stays whole.
    el().key(key).pin(Some(0.0), None, Some(TRACK), Some(0.0)).h(h).inert().linear_gradient(0.0, stops)
}

/// The space under the floating toolbar, above the status bar.
const TOOLBAR_BOTTOM: f32 = 16.0;
/// The height of the floating toolbar.
const TOOLBAR_H: f32 = 36.0;

/// Whether the formatting toolbar shows: source mode, the setting on, a note open and not
/// locked, and not in focus mode.
fn shows_toolbar(v: V) -> bool {
    let s = v.s;
    let locked = s.active.as_deref().is_some_and(|a| s.note_locked(a));
    v.has_doc() && !v.focus() && s.mode == Mode::Source && s.settings().toolbar && !locked
}

/// The width of the note's area: the window less the sidebar and the outline.
fn area_width(v: V) -> f32 {
    v.vw - if v.left_visible() { 248.0 } else { 0.0 } - if v.right_visible() { 236.0 } else { 0.0 }
}

/// The formatting toolbar's place: a band across the bottom of the note that centres the
/// toolbar. The band takes no presses, so a click beside the toolbar reaches the text under it.
fn toolbar_dock(v: V) -> El {
    row().key("toolbar-dock").pin(Some(0.0), None, Some(0.0), Some(TOOLBAR_BOTTOM)).justify_center().child(toolbar(v))
}

/// The formatting toolbar: a pill that floats over the bottom of the note. The note scrolls
/// under it.
fn toolbar(v: V) -> El {
    use super::widgets::{BOLD, BULLETS, CODE, HEADING, IMAGE, ITALIC, LINK, LOCK, MIC, NUMBERS, PIN, QUOTE, STRIKE, TASK, WIKI, floating, icon_toggle};
    use crate::format::Fmt;
    let p = v.p;
    // Beside the sidebar of a small window the buttons move closer, so all of them stay in view.
    let tight = area_width(v) < 540.0;
    let (w, gap, gutter) = if tight { (25.0, 0.0, 3.0) } else { (28.0, 2.0, 5.0) };
    let state = |key: &str, glyph: &'static rune::Icon, help: &str, on: bool| icon_toggle(p, key, glyph, 16.0, help, on).w(w).role("button").help_above();
    let tool = |key: &str, glyph: &'static rune::Icon, help: &str, keys: &[&str]| {
        let e = state(key, glyph, help, false);
        if keys.is_empty() { e } else { e.help_keys([k(keys)]) }
    };
    let fmt = |key: &str, glyph: &'static rune::Icon, help: &str, keys: &[&str], f: Fmt| tool(key, glyph, help, keys).on_press_tx(move |s: &mut App, tx| s.format(f, tx));
    let sep = |key: &str| el().key(key).w(1.0).h(16.0).mx(gutter).fill(p.ring);
    let active = v.s.active.as_deref();
    let pinned = active.is_some_and(|a| v.s.is_pinned(a));
    let open = active.is_some_and(|a| v.s.note_unlocked(a));
    let mut bar = floating(p, row(), theme::bar_shadows(p))
        .key("toolbar")
        .h(TOOLBAR_H)
        .px(4.0)
        .gap(gap)
        .center_y()
        .radius(12.0)
        // A press between the buttons stays on the toolbar. The column under it would move
        // the caret to the end of the note.
        .on_press(|_: &mut App| {})
        .role("toolbar")
        .label("Formatting")
        .child(fmt("fmt-bold", &BOLD, "Bold", &["Mod", "B"], Fmt::Bold))
        .child(fmt("fmt-italic", &ITALIC, "Italic", &["Mod", "I"], Fmt::Italic))
        .child(fmt("fmt-strike", &STRIKE, "Strikethrough", &[], Fmt::Strike))
        .child(fmt("fmt-heading", &HEADING, "Heading", &[], Fmt::Heading))
        .child(sep("sep-1"))
        .child(fmt("fmt-link", &LINK, "Link", &["Mod", "K"], Fmt::Link))
        .child(fmt("fmt-wiki", &WIKI, "Note link", &[], Fmt::Wiki))
        .child(sep("sep-2"))
        .child(fmt("fmt-bullets", &BULLETS, "Bulleted list", &[], Fmt::Bullet))
        .child(fmt("fmt-numbers", &NUMBERS, "Numbered list", &[], Fmt::Number))
        .child(fmt("fmt-task", &TASK, "Task", &[], Fmt::Task))
        .child(fmt("fmt-quote", &QUOTE, "Quote", &[], Fmt::Quote))
        .child(fmt("fmt-code", &CODE, "Code", &[], Fmt::Code))
        .child(sep("sep-3"))
        .child(tool("fmt-image", &IMAGE, "Insert an image", &["Mod", "Shift", "I"]).on_press_tx(|s: &mut App, tx| s.pick_image(tx)));
    // Only macOS and Omarchy have dictation that the button can start.
    if let Some(kind) = v.s.dictation.kind {
        bar = bar.child(tool("fmt-dictate", &MIC, kind.help(), &[]).on_press_tx(|s: &mut App, tx| s.dictate(tx)));
    }
    bar.child(sep("sep-4"))
        // Pins the note to the top of the tree, or unpins it.
        .child(state("fmt-pin", &PIN, if pinned { "Unpin" } else { "Pin to the top of the tree" }, pinned).on_press(|s: &mut App| {
            if let Some(a) = s.active.clone() {
                s.toggle_pin(&a);
            }
        }))
        // A plain note gets a password, and an unlocked note locks again.
        .child(state("fmt-lock", &LOCK, if open { "Lock now. The note needs its password again." } else { "Lock with a password" }, open).on_press_tx(|s: &mut App, tx| s.ask_lock(tx)))
}

fn crumb(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let active = s.active.clone().unwrap_or_default();
    let dir = md::dir(&active).to_string();
    let style = mono(12.0, 400.0);
    let mut r = row().key("crumb").h(24.0).mb(30.0).gap(6.0).center_y();
    if !dir.is_empty() {
        r = r.child(label(dir, style, p.mute)).child(label("/", style, p.mark));
    }
    match &s.renaming {
        None => r.child(
            row()
                .key("crumb-file")
                .px(5.0)
                .py(2.0)
                .mx(-5.0)
                .radius(5.0)
                .hover(p.hover)
                .role("button")
                .label("Rename note")
                .help("Rename note")
                .cursor(rune::Cursor::Text)
                .on_press_tx(|s: &mut App, tx| s.start_rename(tx))
                .child(label(md::base(&active), style, p.ink2))
                .child(label(".md", style, p.mark)),
        ),
        Some(edit) => {
            let w = (edit.text.chars().count() as f32 + 1.0).max(8.0) * 12.0 * 0.6 + 10.0;
            r.child(
                row()
                    .key("rename-row")
                    .center_y()
                    .child(
                        el().key("rename-box").w(w).px(5.0).py(2.0).mx(-5.0).radius(5.0).fill(p.soft).child(
                            text_input(edit, style)
                                .key("rename")
                                .single_line()
                                .w_full()
                                .color(p.ink)
                                .caret(p.ink, p.sel)
                                .on_edit(|s: &mut App| s.renaming.get_or_insert_with(|| TextEdit::new("")))
                                .on_submit(|s: &mut App, tx| s.commit_rename(tx))
                                .on_input_key(|s: &mut App, ev: &KeyEvent, tx: &mut Tx| {
                                    if ev.key == Key::Escape {
                                        s.cancel_rename(tx);
                                        return true;
                                    }
                                    false
                                })
                                .on_window_focus(|_s: &mut App, _f, _tx| {}),
                        ),
                    )
                    .child(label(".md", style, p.mark).ml(5.0)),
            )
        }
    }
}

/// How far the fill of a code block goes past its text on the left and the right.
const CODE_PAD: f32 = 12.0;

fn source(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let doc = s.active_text();
    let style = ed_style(v);
    let edit = s.active.as_ref().and_then(|a| s.edits.get(a));
    let caret = edit.map_or(0, |e| e.focus.min(doc.len()));
    let dim = if v.focus() && s.settings().dim_focus { Some(md::para_range(doc, caret)) } else { None };

    let mut mirror = col().key("hl").w_full().a11y_hidden();
    let mut fence = false;
    // Each line is cached: typing inside a line builds only that line again. A palette keeps its
    // address, so a new theme or a new accent draws every line again.
    let theme_id = (std::ptr::from_ref(p) as usize, s.settings().font.clone(), s.settings().size, s.names_gen);
    // A line is a table row only with the lines around it, so the table parts come first.
    let tables = md::table_lines(doc);
    let last = doc.split('\n').count() - 1;
    for (i, ln) in doc.split('\n').enumerate() {
        let is_f = md::is_fence(ln);
        let in_code = is_f || fence;
        let opacity = dim.map(|(a, b)| if i < a || i > b { 0.28f32 } else { 1.0 });
        let table = tables.get(i).copied().flatten();
        // The first and the last line of a code block have its round corners.
        let ends = (in_code && !fence, in_code && ((is_f && fence) || i == last));
        let version = (ln, in_code, is_f, ends, table, opacity.map(f32::to_bits), &theme_id);
        let names = &s.names;
        mirror = mirror.child(rune::memo(format!("ln-{i}"), version, || {
            let mut line_el;
            if in_code {
                let spans = if is_f { vec![Span { color: Some(p.mark), ..Span::new(0, ln.len()) }] } else { Vec::new() };
                // The fill is wider than the text, and the text keeps its place under the input.
                let (top, bottom) = (if ends.0 { 6.0 } else { 0.0 }, if ends.1 { 6.0 } else { 0.0 });
                line_el = rich(if ln.is_empty() { " ".to_string() } else { ln.to_string() }, spans)
                    .fill(p.code)
                    .corners([top, top, bottom, bottom])
                    .mx(-CODE_PAD)
                    .px(CODE_PAD)
                    .color(p.ink2);
            } else {
                let (spans, strikes) = match table {
                    Some(t) => hl_table(p, ln, t, names),
                    None => hl_line(p, ln, names),
                };
                line_el = rich(if ln.is_empty() { " ".to_string() } else { ln.to_string() }, spans).color(p.ink).span_radius(3.0);
                for (a, b, c) in strikes {
                    line_el = line_el.strike(a, b, Some(c));
                }
            }
            line_el = line_el.font(style).wrap();
            if !in_code {
                line_el = line_el.w_full();
            }
            if let Some(o) = opacity {
                line_el = line_el.opacity(o).opacity_motion(rune::Spring::new(0.2, 0.0));
            }
            line_el
        }));
        if is_f {
            fence = !fence;
        }
    }

    let empty = TextEdit::new("");
    let input = text_input(edit.unwrap_or(&empty), style)
        .key("editor")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .color(Color::TRANSPARENT)
        .caret(p.acc, p.sel_editor)
        .placeholder("Start writing…", p.mute)
        .spellcheck(s.settings().spellcheck)
        .label("Note")
        .on_edit(|s: &mut App| s.cur_edit())
        .on_input_change(|s: &mut App, tx: &mut Tx| {
            s.after_edit();
            typewriter(s, tx);
        })
        .on_input_paste(|s: &mut App, content, tx| s.paste_content(content, tx))
        .on_input_key(on_editor_key);
    el().key("source").w_full().child(mirror).child(input)
}

/// Numbers the ordered list at the caret again. The caret stays after its item's marker.
fn renumber_at_caret(e: &mut TextEdit) {
    let caret = e.focus;
    let edits = md::renumber(&e.text, e.line_of_byte(caret));
    let shift: isize = edits.iter().filter(|(r, _)| r.start < caret).map(|(r, n)| n.len() as isize - r.len() as isize).sum();
    for (r, n) in edits.into_iter().rev() {
        e.set_selection(r.start, r.end);
        e.insert(&n);
    }
    let c = caret.saturating_add_signed(shift);
    e.set_selection(c, c);
}

/// In focus mode, keeps the line being typed near the middle of the window.
fn typewriter(s: &mut App, tx: &mut Tx) {
    if !(s.focus && s.settings().typewriter) {
        return;
    }
    let text = s.active_text().to_string();
    let caret = s.cur_edit().focus.min(text.len());
    let (line, _) = md::line_col(&text, caret);
    let lh = s.settings().size as f32 * 1.75;
    let vh = s.view_h.get();
    tx.scroll_key_to(format!("ln-{line}"), (vh * 0.42 - lh / 2.0).max(0.0));
}

/// The `[[link]]` around the caret, if any.
pub fn link_at_caret(text: &str, caret: usize) -> Option<String> {
    let (_, ls) = md::line_col(text, caret);
    let le = text[ls..].find('\n').map_or(text.len(), |n| ls + n);
    let line = &text[ls..le];
    let col = caret - ls;
    for (t, r) in md::inline_tokens(line) {
        // `[[cat.png]]` names an image, not a note, so there is no note to open or make.
        if t == Tok::Wiki && col >= r.start && col <= r.end && !md::is_image(&md::link_target(&line[r.start + 2..r.end - 2])) {
            return Some(md::link_target(&line[r.start + 2..r.end - 2]).to_string());
        }
    }
    None
}

pub fn follow_link_at_caret(s: &mut App, tx: &mut Tx) {
    let text = s.active_text().to_string();
    let caret = s.cur_edit().focus.min(text.len());
    if let Some(t) = link_at_caret(&text, caret) {
        s.open_link(&t, tx);
    }
}

fn on_editor_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // A caret move that follows a key is not a click (see `App::check_link_click`).
    s.key_moved = true;
    let m = ev.mods;
    match &ev.key {
        // The field would keep Escape, so focus mode and open menus take it here.
        Key::Escape => s.escape(tx),
        Key::Command(c) if (*c == 'b' || *c == 'i') && !m.shift && !m.alt => {
            let mk = if *c == 'b' { "**" } else { "*" };
            let e = s.cur_edit();
            let (a, b) = (e.anchor.min(e.focus), e.anchor.max(e.focus));
            let sel = e.text[a..b].to_string();
            e.insert(&format!("{mk}{sel}{mk}"));
            e.set_selection(a + mk.len(), a + mk.len() + sel.len());
            s.after_edit();
            true
        }
        Key::Enter if m.cmd => {
            follow_link_at_caret(s, tx);
            true
        }
        Key::Tab if !m.cmd && !m.alt => {
            if !m.shift {
                s.cur_edit().insert("  ");
                s.after_edit();
            }
            true
        }
        Key::Enter if !m.shift && !m.alt => {
            let cont = s.settings().continue_lists;
            let e = s.cur_edit();
            if e.anchor == e.focus && cont {
                let pos = e.focus;
                let ls = e.text[..pos].rfind('\n').map_or(0, |i| i + 1);
                let le = e.text[pos..].find('\n').map_or(e.text.len(), |i| pos + i);
                let line = e.text[ls..le].to_string();
                if let Some(l) = md::list_line(&line) {
                    let text_at = match &l.task {
                        Some(t) => t.end + line[t.end..].len() - line[t.end..].trim_start().len(),
                        None => l.after,
                    };
                    if pos - ls >= text_at {
                        if line[text_at..].trim().is_empty() {
                            e.set_selection(ls, le);
                            e.insert("");
                        } else {
                            let mk = match l.number {
                                Some((n, d)) => format!("{}{d}", n + 1),
                                None => line[l.marker.clone()].to_string(),
                            };
                            let spaces = &line[l.marker.end..l.after];
                            let task = if l.task.is_some() { "[ ] " } else { "" };
                            let ins = format!("\n{}{mk}{spaces}{task}", &line[..l.indent]);
                            // The items under the new one move down a number, in the same undo step.
                            e.undo_group(|e| {
                                e.insert(&ins);
                                if l.number.is_some() {
                                    renumber_at_caret(e);
                                }
                            });
                        }
                        s.after_edit();
                        typewriter(s, tx);
                        return true;
                    }
                }
            }
            s.cur_edit().insert("\n");
            s.after_edit();
            typewriter(s, tx);
            true
        }
        _ => false,
    }
}

/// Source highlighting for a table line: the pipes and the delimiter row in the marker colour,
/// the header cells bold, and inline Markdown in each cell.
pub fn hl_table(p: &Pal, ln: &str, part: md::TableLine, names: &md::Names) -> (Vec<Span>, Vec<(usize, usize, Color)>) {
    let mut spans = Vec::new();
    let mut strikes = Vec::new();
    if part == md::TableLine::Delim {
        spans.push(Span { color: Some(p.mark), ..Span::new(0, ln.len()) });
        return (spans, strikes);
    }
    for i in md::table_pipes(ln) {
        spans.push(Span { color: Some(p.mark), weight: Some(400.0), ..Span::new(i, i + 1) });
    }
    let base = if part == md::TableLine::Head { Base { weight: Some(600.0), color: Some(p.ink), italic: false, strike: false } } else { Base::default() };
    for r in md::table_cells(ln) {
        hl_inline(p, ln, r, base, names, &mut spans, &mut strikes);
    }
    (spans, strikes)
}

/// Source highlighting for one line: spans and strikethrough ranges, as the design's `hlLine`.
pub fn hl_line(p: &Pal, ln: &str, names: &md::Names) -> (Vec<Span>, Vec<(usize, usize, Color)>) {
    let mut spans = Vec::new();
    let mut strikes = Vec::new();
    let mk = |a: usize, b: usize| Span { color: Some(p.mark), weight: Some(400.0), ..Span::new(a, b) };
    if let Some((_, start)) = md::heading_line(ln) {
        spans.push(Span { color: Some(p.acc.alpha(0.6)), ..Span::new(0, start) });
        let base = Base { weight: Some(600.0), color: Some(p.ink), italic: false, strike: false };
        hl_inline(p, ln, start..ln.len(), base, names, &mut spans, &mut strikes);
        return (spans, strikes);
    }
    if md::is_hr(ln) {
        spans.push(mk(0, ln.len()));
        return (spans, strikes);
    }
    if let Some(q) = md::quote_prefix(ln) {
        spans.push(Span { color: Some(p.acc), ..Span::new(0, q) });
        hl_inline(p, ln, q..ln.len(), Base { weight: None, color: Some(p.ink2), italic: true, strike: false }, names, &mut spans, &mut strikes);
        return (spans, strikes);
    }
    if let Some(l) = md::list_line(ln) {
        spans.push(Span { color: Some(p.acc), ..Span::new(l.marker.start, l.after) });
        let mut base = Base::default();
        let from = match &l.task {
            Some(t) => {
                // The design's box match takes exactly one whitespace character after `]`.
                spans.push(Span { color: Some(if l.done { p.mute } else { p.acc }), ..Span::new(t.start, t.end) });
                if l.done {
                    base = Base { weight: None, color: Some(p.mute), italic: false, strike: true };
                }
                t.end
            }
            None => l.after,
        };
        hl_inline(p, ln, from..ln.len(), base, names, &mut spans, &mut strikes);
        return (spans, strikes);
    }
    hl_inline(p, ln, 0..ln.len(), Base::default(), names, &mut spans, &mut strikes);
    (spans, strikes)
}

#[derive(Clone, Copy, Default)]
struct Base {
    weight: Option<f32>,
    color: Option<Color>,
    italic: bool,
    strike: bool,
}

/// Inline highlighting for the bytes `range` of a line.
fn hl_inline(p: &Pal, ln: &str, range: std::ops::Range<usize>, base: Base, names: &md::Names, spans: &mut Vec<Span>, strikes: &mut Vec<(usize, usize, Color)>) {
    let from = range.start;
    let s = &ln[range];
    let plain = |a: usize, b: usize, spans: &mut Vec<Span>, strikes: &mut Vec<(usize, usize, Color)>| {
        if a >= b {
            return;
        }
        spans.push(Span { weight: base.weight, color: base.color, italic: base.italic, ..Span::new(from + a, from + b) });
        if base.strike {
            strikes.push((from + a, from + b, p.mark));
        }
    };
    let styled = |a: usize, b: usize, sp: Span, spans: &mut Vec<Span>, strikes: &mut Vec<(usize, usize, Color)>| {
        if a >= b {
            return;
        }
        let mut x = Span { start: (from + a) as u32, end: (from + b) as u32, ..sp };
        if x.weight.is_none() {
            x.weight = base.weight;
        }
        if x.color.is_none() {
            x.color = base.color;
        }
        x.italic = x.italic || base.italic;
        spans.push(x);
        if base.strike {
            strikes.push((from + a, from + b, p.mark));
        }
    };
    let mk = |a: usize, b: usize, spans: &mut Vec<Span>| {
        if a < b {
            spans.push(Span { color: Some(p.mark), weight: Some(400.0), ..Span::new(from + a, from + b) });
        }
    };
    let mut last = 0;
    for (t, r) in md::inline_tokens(s) {
        plain(last, r.start, spans, strikes);
        let (a, b) = (r.start, r.end);
        match t {
            Tok::Code => {
                mk(a, a + 1, spans);
                styled(a + 1, b - 1, Span { bg: Some(p.code), color: Some(p.ink2), ..Span::default() }, spans, strikes);
                mk(b - 1, b, spans);
            }
            Tok::Wiki => {
                let inner = &s[a + 2..b - 2];
                let image = md::is_image(&md::link_target(inner));
                let ok = names.resolve(&md::link_target(inner)).is_some();
                mk(a, a + 2, spans);
                // An image embed is no note link: it gets the second ink and no underline.
                let sp = if image {
                    Span { color: Some(p.ink2), ..Span::default() }
                } else {
                    Span { color: Some(if ok { p.acc } else { p.mute }), underline: Some(if ok { p.link_line } else { p.mark }), ..Span::default() }
                };
                styled(a + 2, b - 2, sp, spans, strikes);
                mk(b - 2, b, spans);
            }
            Tok::Bold => {
                mk(a, a + 2, spans);
                styled(a + 2, b - 2, Span { weight: Some(600.0), color: Some(p.ink), ..Span::default() }, spans, strikes);
                mk(b - 2, b, spans);
            }
            Tok::Italic => {
                mk(a, a + 1, spans);
                styled(a + 1, b - 1, Span { italic: true, ..Span::default() }, spans, strikes);
                mk(b - 1, b, spans);
            }
            Tok::Strike => {
                mk(a, a + 2, spans);
                styled(a + 2, b - 2, Span { color: Some(p.mute), ..Span::default() }, spans, strikes);
                strikes.push((from + a + 2, from + b - 2, p.mute));
                mk(b - 2, b, spans);
            }
            Tok::Link => {
                let j = s[a..b].find("](").map_or(b, |j| a + j);
                mk(a, a + 1, spans);
                styled(a + 1, j, Span { color: Some(p.acc), ..Span::default() }, spans, strikes);
                mk(j, b, spans);
            }
            Tok::Tag => {
                styled(a, b, Span { color: Some(p.acc), bg: Some(p.soft), ..Span::default() }, spans, strikes);
            }
        }
        last = b;
    }
    plain(last, s.len(), spans, strikes);
}

fn focus_hint(v: V) -> El {
    let p = v.p;
    let wc = md::words(v.s.active_text());
    row()
        .key("focus-hint")
        .pin(Some(0.0), None, Some(0.0), Some(14.0))
        .justify_center()
        .inert()
        .child(label(format!("{} {} · esc to leave focus", group(wc), if wc == 1 { "word" } else { "words" }), mono(11.5, 400.0), p.mute))
}

/// 1234 as "1,234", as `toLocaleString` writes it in English.
pub fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn no_tab(v: V) -> El {
    let p = v.p;
    let hints: [(&str, &[&str], fn(&mut App, &mut Tx)); 4] = [
        ("Open a note", &["Mod", "O"], |s, tx| s.open_palette(crate::app::PalMode::Files, tx)),
        ("New note", &["Mod", "N"], |s, tx| s.new_note(None, tx)),
        ("All commands", &["Mod", "P"], |s, tx| s.open_palette(crate::app::PalMode::Commands, tx)),
        ("Search", &["Mod", "Shift", "F"], |s, tx| s.open_search(tx)),
    ];
    let mut c = col().key("hints").w(260.0).gap(12.0);
    for (i, (l, keys, run)) in hints.into_iter().enumerate() {
        c = c.child(
            row()
                .key(format!("hint-{i}"))
                .gap(24.0)
                .justify_between()
                .hover_group()
                .role("button")
                .on_press_tx(move |s: &mut App, tx| run(s, tx))
                .child(label(l, mono(12.5, 400.0), p.ink2).group_color(p.acc))
                .child(label(k(keys), mono(12.5, 400.0), p.mute)),
        );
    }
    c
}

fn empty_vault(v: V) -> El {
    let p = v.p;
    let path = v.s.vault.as_ref().map_or(String::new(), |x| crate::store::tilde(&x.path));
    col()
        .key("empty-vault")
        .max_w(380.0)
        .gap(14.0)
        .items_start()
        .child(label("Nothing here yet.", theme::serif(32.0, 400.0).lh(32.0 * 1.15), p.ink))
        .child(text(md::pretty(&format!("Notes you write here are saved as plain .md files in {path}."))).font(sans(14.0, 400.0).lh(14.0 * 1.6)).color(p.ink2).wrap())
        .child(
            row()
                .key("first-note")
                .h(34.0)
                .mt(6.0)
                .px(14.0)
                .gap(12.0)
                .center_y()
                .radius(8.0)
                .fill(p.button)
                .hover(p.button_hover)
                .role("button")
                .on_press_tx(|s: &mut App, tx| s.new_note(None, tx))
                .child(label("Create your first note", sans(13.5, 500.0), p.on_acc))
                .child(label(k(&["Mod", "N"]), mono(11.0, 400.0), p.on_acc.alpha(0.8))),
        )
}

#[cfg(test)]
mod tests {
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    /// Enter after an item of a numbered list moves the items under it down a number, and one
    /// undo takes the new item and the new numbers back.
    #[test]
    fn enter_numbers_the_list_again() {
        let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("quire-enter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // SAFETY: the ENV lock keeps other tests that read these variables out.
        unsafe {
            std::env::set_var("HOME", &dir);
            std::env::set_var("XDG_CONFIG_HOME", dir.join("cfg"));
            std::env::set_var("XDG_DATA_HOME", dir.join("data"));
        }
        let mut rt = Runtime::new(crate::app::init(), crate::ui::view, (1280.0, 800.0), Env { system_dark: false, scale: 1.0 });
        rt.frame(1.0 / 60.0);
        rt.update(|s, tx| {
            s.mode = crate::app::Mode::Source;
            let a = s.active.clone().unwrap();
            let start = "1. a\n2. b\n3. c\n2. d";
            s.set_text(&a, start.into());
            let e = s.cur_edit();
            e.set_selection(4, 4);
            let enter = KeyEvent { key: Key::Enter, mods: Mods::default() };
            assert!(super::on_editor_key(s, &enter, tx));
            s.cur_edit().insert("x");
            s.after_edit();
            assert_eq!(s.active_text(), "1. a\n2. x\n3. b\n4. c\n5. d");
            // The caret sits after the typed text.
            assert_eq!(s.cur_edit().focus, "1. a\n2. x".len());
            let e = s.cur_edit();
            e.undo();
            assert_eq!(e.text, "1. a\n2. \n3. b\n4. c\n5. d");
            e.undo();
            assert_eq!(e.text, start, "one undo takes the item and the numbers back");
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
