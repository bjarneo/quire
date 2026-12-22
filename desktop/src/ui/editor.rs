//! The editor body: sidebar, the sheet with the note, the outline and the status bar.
//!
//! Source mode works as the design does: highlighted lines draw underneath, and a text field
//! with transparent text lies over them and takes the typing. Both lay out the same text in the
//! same font at the same width, so the caret and selection land on the drawn glyphs.

use std::ops::Range;

use rune::{Color, El, Key, KeyEvent, ScrollSpec, Span, TextEdit, TextStyle, Tx, col, el, rich, row, text, text_input};

use super::scroll_bar::{TRACK, scroll_area};
use super::widgets::label;
use super::{V, outline, preview, sidebar};
use crate::app::{App, Mode};
use crate::keys::k;
use crate::md::{self, Line, Tok, Token};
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
        // Image files dropped on the note link at the caret. For other files a notice says what a
        // note takes.
        sheet = sheet
            .on_drop_files(|s: &mut App, files, tx| {
                s.drop_over = false;
                s.insert_images(files, tx);
            })
            .accepts_extensions(&md::IMAGE_EXT)
            .on_drop_rejected(|s: &mut App, files, tx| {
                s.insert_images(files, tx);
            })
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
        // The buttons leave the keys in the note.
        .preserve_focus_on_press(true)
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
                        ),
                    )
                    .child(label(".md", style, p.mark).ml(5.0)),
            )
        }
    }
}

/// How far the fill of a code block goes past its text on the left and the right.
const CODE_PAD: f32 = 12.0;

/// Lines in one cached part of the source. Typing builds the part around the caret again. For
/// the rest of a long note, a frame checks one version for each part.
const PART: usize = 64;

fn source(v: V) -> El {
    let p = v.p;
    let s = v.s;
    let doc = s.active_text();
    let style = ed_style(v);
    let edit = s.active.as_ref().and_then(|a| s.edits.get(a));
    let caret = edit.map_or(0, |e| e.focus.min(doc.len()));
    let dim = if v.focus() && s.settings().dim_focus { Some(md::para_range(doc, caret)) } else { None };
    // Typewriter scrolling needs the row of the caret, so the letter at the caret gets a key.
    let row_at = (v.focus() && s.settings().typewriter).then(|| md::line_col(doc, caret));

    let mut mirror = col().key("hl").w_full().a11y_hidden();
    // A palette keeps its address, so a new theme or a new accent draws every line again.
    let look = (std::ptr::from_ref(p) as usize, &s.settings().font, s.settings().size, s.names_gen);
    // What a line is can depend on the lines around it, so the kinds come first.
    let lines: Vec<&str> = doc.split('\n').collect();
    let kinds = md::line_kinds(&lines);
    let code = |i: usize| matches!(kinds.get(i), Some(Line::Fence | Line::Code));
    // Whether the code block of the line above goes on.
    let mut open = false;
    // The first and the last line of a code block have its round corners.
    let ends: Vec<(bool, bool)> = (0..lines.len())
        .map(|i| {
            let ends = (code(i) && !open, code(i) && ((kinds[i] == Line::Fence && open) || !code(i + 1)));
            open = code(i) && !ends.1;
            ends
        })
        .collect();
    for (n, part) in lines.chunks(PART).enumerate() {
        let from = n * PART;
        let to = from + part.len();
        let (kinds, ends) = (&kinds[from..to], &ends[from..to]);
        // The lines of this part that focus mode does not dim.
        let bright = dim.map(|(a, b)| a.max(from)..(b + 1).min(to)).map(|r| if r.is_empty() { 0..0 } else { r });
        // The line of the caret and the byte in it, when it is in this part.
        let caret_in = row_at.filter(|(i, _)| (from..to).contains(i)).map(|(i, start)| (i, caret - start));
        let names = &s.names;
        mirror = mirror.child(rune::memo(format!("part-{n}"), (part, kinds, ends, &bright, caret_in, &look), || {
            col().w_full().children(part.iter().enumerate().map(|(k, ln)| {
                let i = from + k;
                let mut line = source_line(p, ln, kinds[k], ends[k], names).font(style).wrap().key(format!("ln-{i}"));
                if let Some((_, at)) = caret_in.filter(|(n, _)| *n == i) {
                    line = line.text_highlight(rune::TextHighlight::new(letter_at(ln, at), Color::TRANSPARENT).key("caret-row"));
                }
                match &bright {
                    Some(r) => line.opacity(if r.contains(&i) { 1.0 } else { 0.28 }).opacity_motion(rune::Spring::new(0.2, 0.0)),
                    None => line,
                }
            }))
        }));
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
        .on_input_key(on_editor_key)
        // Each line has its own layout, so a key press shapes one line and not the whole note.
        .dir_by_paragraph();
    el().key("source").w_full().child(mirror).child(input)
}

/// One line of the source with its highlights. `ends` says whether it is the first and the last
/// line of its code block.
fn source_line(p: &Pal, ln: &str, kind: Line, ends: (bool, bool), names: &md::Names) -> El {
    #[cfg(test)]
    crate::speed_tests::ran("source_line");
    let text = if ln.is_empty() { " ".to_string() } else { ln.to_string() };
    if matches!(kind, Line::Fence | Line::Code) {
        let spans = if kind == Line::Fence { vec![Span { color: Some(p.mark), ..Span::new(0, ln.len()) }] } else { Vec::new() };
        // The fill is wider than the text, and the text keeps its place under the input.
        let (top, bottom) = (if ends.0 { 6.0 } else { 0.0 }, if ends.1 { 6.0 } else { 0.0 });
        return rich(text, spans).fill(p.code).corners([top, top, bottom, bottom]).mx(-CODE_PAD).px(CODE_PAD).color(p.ink2);
    }
    let (spans, strikes) = hl_line(p, ln, kind, names);
    strikes.into_iter().fold(rich(text, spans).color(p.ink).span_radius(3.0).w_full(), |line, (a, b, c)| line.strike(a, b, Some(c)))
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

/// Tab: two spaces at the caret, or before each selected line. Selected text stays.
fn indent(e: &mut TextEdit) {
    let (a, b) = (e.anchor.min(e.focus), e.anchor.max(e.focus));
    if a == b {
        e.insert("  ");
        return;
    }
    let first = e.text[..a].rfind('\n').map_or(0, |i| i + 1);
    // A selection of whole lines ends at the start of the next line. That line stays.
    let last = if e.text[..b].ends_with('\n') { b - 1 } else { b };
    let pad = |l: &str| if l.is_empty() { String::new() } else { format!("  {l}") };
    let lines: Vec<String> = e.text[first..last].split('\n').map(pad).collect();
    let lines = lines.join("\n");
    let (a2, b2) = (if e.text[first..].starts_with('\n') { a } else { a + 2 }, b + lines.len() - (last - first));
    let (anchor, focus) = if e.anchor <= e.focus { (a2, b2) } else { (b2, a2) };
    e.undo_group(|e| {
        e.set_selection(first, last);
        e.insert(&lines);
        e.set_selection(anchor, focus);
    });
}

/// The bytes of the letter at `col` in a line, or of the last letter at the end of the line.
fn letter_at(line: &str, col: usize) -> std::ops::Range<usize> {
    let start = if col < line.len() { col } else { line.char_indices().last().map_or(0, |(i, _)| i) };
    start..start + line[start..].chars().next().map_or(0, char::len_utf8)
}

/// In focus mode, keeps the line being typed near the middle of the window. In a paragraph that
/// wraps, it is the row of the caret.
fn typewriter(s: &mut App, tx: &mut Tx) {
    if !(s.focus && s.settings().typewriter) {
        return;
    }
    let text = s.active_text().to_string();
    let caret = s.cur_edit().focus.min(text.len());
    let (line, start) = md::line_col(&text, caret);
    let empty = text[start..].split('\n').next().is_none_or(str::is_empty);
    let lh = s.settings().size as f32 * 1.75;
    let vh = s.view_h.get();
    // An empty line has no letter, so the line itself lands there.
    let key = if empty { format!("ln-{line}") } else { "caret-row".into() };
    tx.scroll_key_to(key, (vh * 0.42 - lh / 2.0).max(0.0));
}

/// The note that the `[[link]]` around the caret names, if any. Code holds no links.
pub fn link_at_caret(text: &str, caret: usize) -> Option<String> {
    let (_, ls) = md::line_col(text, caret);
    let le = text[ls..].find('\n').map_or(text.len(), |n| ls + n);
    let col = caret - ls;
    // `[[cat.png]]` names an image, not a note, so there is no note to open or make.
    let link = md::inline_tokens(&text[ls..le]).into_iter().find(|t| t.kind == Tok::Wiki && t.range.start <= col && col <= t.range.end && !md::is_image(&t.url))?;
    (!md::in_code(text, ls)).then_some(link.url)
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
        // The field would keep Escape, so focus mode and open menus take it here. With nothing
        // open, the field would give up the keys, and the next words would be lost.
        Key::Escape => {
            s.escape(tx);
            true
        }
        Key::Enter if m.cmd => {
            follow_link_at_caret(s, tx);
            true
        }
        Key::Tab if !m.cmd && !m.alt => {
            if !m.shift {
                indent(s.cur_edit());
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
                if let Some(l) = md::item_at(&e.text, pos) {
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
fn hl_table(p: &Pal, ln: &str, part: Line, names: &md::Names) -> (Vec<Span>, Vec<(usize, usize, Color)>) {
    let mut spans = Vec::new();
    let mut strikes = Vec::new();
    if part == Line::TableDelim {
        spans.push(Span { color: Some(p.mark), ..Span::new(0, ln.len()) });
        return (spans, strikes);
    }
    for i in md::table_pipes(ln) {
        spans.push(Span { color: Some(p.mark), weight: Some(400.0), ..Span::new(i, i + 1) });
    }
    let base = if part == Line::TableHead { Base { weight: Some(600.0), color: Some(p.ink), ..Base::default() } } else { Base::default() };
    for r in md::table_cells(ln) {
        hl_inline(p, ln, r, base, names, &mut spans, &mut strikes);
    }
    (spans, strikes)
}

/// Source highlighting for one line: spans and strikethrough ranges, as the design's `hlLine`.
pub fn hl_line(p: &Pal, ln: &str, kind: Line, names: &md::Names) -> (Vec<Span>, Vec<(usize, usize, Color)>) {
    if matches!(kind, Line::TableHead | Line::TableDelim | Line::TableRow) {
        return hl_table(p, ln, kind, names);
    }
    let mut spans = Vec::new();
    let mut strikes = Vec::new();
    let mk = |a: usize, b: usize| Span { color: Some(p.mark), weight: Some(400.0), ..Span::new(a, b) };
    if let Some((_, r)) = md::heading_line(ln).filter(|_| kind == Line::Heading) {
        let start = r.start;
        spans.push(Span { color: Some(p.acc.alpha(0.6)), ..Span::new(0, start) });
        let base = Base { weight: Some(600.0), color: Some(p.ink), ..Base::default() };
        hl_inline(p, ln, start..ln.len(), base, names, &mut spans, &mut strikes);
        return (spans, strikes);
    }
    if kind == Line::Rule {
        spans.push(mk(0, ln.len()));
        return (spans, strikes);
    }
    if let Some(q) = md::quote_prefix(ln).filter(|_| kind == Line::Quote) {
        spans.push(Span { color: Some(p.acc), ..Span::new(0, q) });
        hl_inline(p, ln, q..ln.len(), Base { color: Some(p.ink2), italic: true, ..Base::default() }, names, &mut spans, &mut strikes);
        return (spans, strikes);
    }
    if let Some(l) = md::list_line(ln).filter(|_| kind == Line::Item) {
        spans.push(Span { color: Some(p.acc), ..Span::new(l.marker.start, l.after) });
        let mut base = Base::default();
        let from = match &l.task {
            Some(t) => {
                // The design's box match takes exactly one whitespace character after `]`.
                spans.push(Span { color: Some(if l.done { p.mute } else { p.acc }), ..Span::new(t.start, t.end) });
                if l.done {
                    base = Base { color: Some(p.mute), strike: true, ..Base::default() };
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
    /// Inside the text of a link, which keeps its colour.
    link: bool,
}

/// Inline highlighting for the bytes `range` of a line.
fn hl_inline(p: &Pal, ln: &str, range: Range<usize>, base: Base, names: &md::Names, spans: &mut Vec<Span>, strikes: &mut Vec<(usize, usize, Color)>) {
    let s = &ln[range.clone()];
    Marks { p, s, from: range.start, names, spans, strikes }.tokens(0..s.len(), &md::inline_tokens(s), base);
}

/// Styles the inline marks of the text `s`, which starts at byte `from` of its line.
struct Marks<'a> {
    p: &'a Pal,
    s: &'a str,
    from: usize,
    names: &'a md::Names,
    spans: &'a mut Vec<Span>,
    strikes: &'a mut Vec<(usize, usize, Color)>,
}

impl Marks<'_> {
    fn text(&mut self, r: Range<usize>, base: Base, sp: Span) {
        if r.is_empty() {
            return;
        }
        let (a, b) = (self.from + r.start, self.from + r.end);
        self.spans.push(Span { weight: base.weight, color: sp.color.or(base.color), italic: base.italic, bg: sp.bg, underline: sp.underline, ..Span::new(a, b) });
        if base.strike {
            self.strikes.push((a, b, self.p.mark));
        }
    }

    fn mark(&mut self, r: Range<usize>) {
        if !r.is_empty() {
            self.spans.push(Span { color: Some(self.p.mark), weight: Some(400.0), ..Span::new(self.from + r.start, self.from + r.end) });
        }
    }

    /// The bytes `r` of the text, which hold these tokens.
    fn tokens(&mut self, r: Range<usize>, mut tokens: &[Token], base: Base) {
        let p = self.p;
        let mut last = r.start;
        while let Some(t) = tokens.first() {
            self.text(last..t.range.start, base, Span::default());
            last = t.range.end;
            let own;
            (own, tokens) = tokens[1..].split_at(md::inside(tokens));
            let (all, inner) = (t.range.clone(), t.inner.clone());
            match t.kind {
                Tok::Escape => self.text(all, base, Span::default()),
                Tok::Tag => self.text(all, base, Span { color: Some(p.acc), bg: Some(p.soft), ..Span::default() }),
                Tok::Code => {
                    self.mark(all.start..inner.start);
                    self.text(inner.clone(), base, Span { bg: Some(p.code), color: Some(p.ink2), ..Span::default() });
                    self.mark(inner.end..all.end);
                }
                Tok::Wiki => {
                    let ok = self.names.resolve(&t.url).is_some();
                    self.mark(all.start..all.start + 2);
                    // A link to an image file is no note link: it gets the second ink and no underline.
                    let sp = if md::is_image(&t.url) {
                        Span { color: Some(p.ink2), ..Span::default() }
                    } else {
                        Span { color: Some(if ok { p.acc } else { p.mute }), underline: Some(if ok { p.link_line } else { p.mark }), ..Span::default() }
                    };
                    self.text(all.start + 2..all.end - 2, base, sp);
                    self.mark(all.end - 2..all.end);
                }
                Tok::Image if self.s[..all.end].ends_with("]]") => {
                    self.text(all.start..all.start + 1, base, Span::default());
                    self.mark(all.start + 1..all.start + 3);
                    self.text(all.start + 3..all.end - 2, base, Span { color: Some(p.ink2), ..Span::default() });
                    self.mark(all.end - 2..all.end);
                }
                Tok::Bold | Tok::Italic | Tok::Strike | Tok::Link | Tok::Image => {
                    let own_base = match t.kind {
                        Tok::Bold => Base { weight: Some(600.0), color: if base.link { base.color } else { Some(p.ink) }, ..base },
                        Tok::Italic => Base { italic: true, ..base },
                        Tok::Strike => Base { color: Some(p.mute), ..base },
                        _ => Base { color: Some(p.acc), link: true, ..base },
                    };
                    // The `!` of an image stays plain.
                    let start = all.start + usize::from(t.kind == Tok::Image);
                    self.text(all.start..start, base, Span::default());
                    self.mark(start..inner.start);
                    self.tokens(inner.clone(), own, own_base);
                    if t.kind == Tok::Strike {
                        self.strikes.push((self.from + inner.start, self.from + inner.end, p.mute));
                    }
                    self.mark(inner.end..all.end);
                }
            }
        }
        self.text(last..r.end, base, Span::default());
    }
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
