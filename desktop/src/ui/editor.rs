//! The window under the title bar: the sidebar, the note with the line under it, and the outline.
//!
//! Source mode works as the design does: highlighted lines draw underneath, and a text field
//! with transparent text lies over them and takes the typing. Both lay out the same text in the
//! same font at the same width, so the caret and selection land on the drawn glyphs.

use std::ops::Range;

use rune::{Color, El, Key, KeyEvent, ScrollSpec, Span, TextEdit, TextStyle, Transition, Tx, col, el, rich, row, text, text_input};

use super::scroll_bar::{TRACK, bare_area, scroll_area};
use super::widgets::{label, primary_button};
use super::{BAR_H, V, foot, outline, preview, sidebar};
use crate::app::{App, Mode};
use crate::keys::k;
use crate::md::{self, Line, Tok, Token};
use crate::theme::{self, Pal, sans};

/// The space over the first line of the note. The line under the tree's first row is on the same
/// height as this line.
const TOP: f32 = 42.0;
/// How far the note fades out at the edges of its area.
const FADE: f32 = 28.0;
/// The page colour behind the hint of focus mode, and how far the note fades out above it.
const HINT: (f32, f32) = (34.0, 56.0);

pub fn body(v: V) -> El {
    let p = v.p;
    let focus = v.focus();
    let mut sheet = col().key("sheet").grow(1.0).min_w(0.0).min_h(0.0).h_full().child(doc_scroll(v));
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
        sheet = if focus { sheet.child(bottom_veil(p, "focus-veil", HINT.0, HINT.1)).child(focus_hint(v)) } else { sheet.child(foot::foot(v)) };
    }
    let mut r = row().key("body").grow(1.0).min_h(0.0).w_full();
    if v.left_visible() {
        r = r.child(sidebar::sidebar(v));
    }
    r = r.child(sheet);
    if v.right_visible() {
        r = r.child(outline::outline(v));
    }
    r
}

/// The editor font at the configured size, with the design's 1.75 line height.
pub fn ed_style(v: V) -> TextStyle {
    let set = v.s.settings();
    let size = set.size as f32;
    TextStyle::new(size, 400.0).family(theme::editor_font(&set.font).family).lh(size * 1.75).features("'liga' 0, 'clig' 0, 'calt' 0")
}

fn doc_scroll(v: V) -> El {
    let s = v.s;
    let focus = v.focus();
    let mut content = col().key("doc-content").w_full().items_center();
    if v.has_doc() {
        let (pad_t, pad_b) = if focus { (v.vh * 0.16, v.vh * 0.48) } else { (TOP, v.vh * 0.38) };
        let mut column = col()
            .key("doc-col")
            .w_full()
            .pt(pad_t)
            .pb(pad_b)
            .px(v.pad_x())
            .on_press_tx(|s: &mut App, tx| {
                // A click below the text puts the caret at the end, as the design's column does.
                if s.mode == Mode::Source {
                    let e = s.cur_edit();
                    let n = e.text.len();
                    e.set_selection(n, n);
                    s.focus_editor(tx);
                }
            });
        if let Some(w) = v.column_w() {
            column = column.max_w(w);
        }
        let locked = s.active.as_deref().is_some_and(|a| s.note_locked(a));
        let note = if locked {
            super::lock::panel(v)
        } else if s.mode == Mode::Source {
            source(v)
        } else {
            preview::preview(v)
        };
        // The text lands at once. Lines that slide from their old places cross each other when
        // another note opens or when you press Enter, and so does old text that fades out. The
        // place of the note still moves, when the outline or focus mode comes and goes.
        let at_once = Transition::none();
        let place = col().key("note-place").w_full().child(note.instant_changes().transition(at_once)).transition(at_once);
        content = content.child(column.child(place).transition(at_once));
    } else {
        let empty = if s.files().is_empty() { empty_vault(v) } else { no_tab(v) };
        // The bar under a note is not there, so the middle is a little higher than half way.
        content = content.min_h(v.vh - BAR_H).justify_center().padding(40.0).pb(40.0 + BAR_H).child(empty.instant_changes().transition(Transition::none()));
    }
    // A scroll viewport is a column: in a row its content would stretch to the viewport's
    // height and leave nothing to scroll.
    let scroll = col().min_w(0.0).scroll(ScrollSpec { stick_bottom: false }).child(content);
    // Focus mode is the note alone, without a scroll bar. The caret stays clear of the hint.
    if focus {
        return bare_area("doc-scroll", scroll.scroll_margin(HINT.0 + HINT.1));
    }
    // The caret stays clear of the fade while you type.
    scroll_area(v, "doc-scroll", scroll.scroll_edge_fade(FADE).scroll_margin(FADE))
}

/// The page colour over the bottom of the note: solid for `solid` points, then clear over the
/// next `fade` points. The note scrolls under it and fades out before it reaches the hint, so no
/// half line of text shows beside it. It takes no presses.
fn bottom_veil(p: &Pal, key: &str, solid: f32, fade: f32) -> El {
    let h = solid + fade;
    // An ease in and out, in five steps. A straight ramp shows its two ends as edges.
    let ramp = [(0.0, 1.0), (0.25, 0.86), (0.5, 0.5), (0.75, 0.14), (1.0, 0.0)];
    let stops: Vec<(f32, Color)> = std::iter::once((0.0, p.bg)).chain(ramp.map(|(t, a)| ((solid + t * fade) / h, p.bg.alpha(a)))).collect();
    // The scroll bar beside it stays whole.
    el().key(key).pin(Some(0.0), None, Some(TRACK), Some(0.0)).h(h).inert().linear_gradient(0.0, stops)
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
    // Focus mode keeps the row of the caret in view when it starts, while you type and when it
    // ends, so the letter at the caret gets a key.
    let row_at = md::line_col(doc, caret);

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
        let caret_in = (from..to).contains(&row_at.0).then(|| (row_at.0, caret - row_at.1));
        let names = &s.names;
        mirror = mirror.child(rune::memo(format!("part-{n}"), (part, kinds, ends, &bright, caret_in, &look), || {
            col().w_full().children(part.iter().enumerate().map(|(k, ln)| {
                let i = from + k;
                let mut line = source_line(p, ln, kinds[k], ends[k], names).font(style).wrap().key(format!("ln-{i}"));
                if let Some((_, at)) = caret_in.filter(|(n, _)| *n == i) {
                    line = line.text_highlight(rune::TextHighlight::new(letter_at(ln, at), Color::TRANSPARENT).key("caret-row"));
                }
                match &bright {
                    Some(r) => line.opacity(if r.contains(&i) { 1.0 } else { 0.28 }),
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
    let lh = s.settings().size as f32 * 1.75;
    let vh = s.view_h.get();
    tx.scroll_key_to(caret_row(s), (vh * 0.42 - lh / 2.0).max(0.0));
}

/// Keeps the caret in the window when focus mode starts or ends, because the note moves then.
pub fn keep_caret_in_view(s: &mut App, tx: &mut Tx) {
    let open = s.active.as_deref().is_some_and(|a| !s.note_locked(a));
    if open && s.mode == Mode::Source {
        tx.scroll_into_view(caret_row(s));
    }
}

/// The key of the row of the caret. An empty line has no letter, so it is the line itself.
fn caret_row(s: &mut App) -> String {
    let text = s.active_text().to_string();
    let caret = s.cur_edit().focus.min(text.len());
    let (line, start) = md::line_col(&text, caret);
    let empty = text[start..].split('\n').next().is_none_or(str::is_empty);
    if empty { format!("ln-{line}") } else { "caret-row".into() }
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
        spans.push(Span { color: Some(p.mute), weight: Some(400.0), ..Span::new(0, start) });
        let base = Base { weight: Some(600.0), color: Some(p.ink), ..Base::default() };
        hl_inline(p, ln, start..ln.len(), base, names, &mut spans, &mut strikes);
        return (spans, strikes);
    }
    if kind == Line::Rule {
        spans.push(mk(0, ln.len()));
        return (spans, strikes);
    }
    if let Some(q) = md::quote_prefix(ln).filter(|_| kind == Line::Quote) {
        spans.push(Span { color: Some(p.mute), ..Span::new(0, q) });
        hl_inline(p, ln, q..ln.len(), Base { color: Some(p.ink2), italic: true, ..Base::default() }, names, &mut spans, &mut strikes);
        return (spans, strikes);
    }
    if let Some(l) = md::list_line(ln).filter(|_| kind == Line::Item) {
        spans.push(Span { color: Some(p.mute), ..Span::new(l.marker.start, l.after) });
        let mut base = Base::default();
        let from = match &l.task {
            Some(t) => {
                // The box match takes exactly one whitespace character after `]`.
                spans.push(Span { color: Some(p.mute), ..Span::new(t.start, t.end) });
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
                Tok::Tag => self.text(all, base, Span { color: Some(p.acc), ..Span::default() }),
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
        .child(label(format!("{} {} · Esc to leave focus", group(wc), if wc == 1 { "word" } else { "words" }), sans(12.0, 400.0), p.mute))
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
    let mut c = col().key("hints").w(264.0);
    for (i, (l, keys, run)) in hints.into_iter().enumerate() {
        c = c.child(
            row()
                .key(format!("hint-{i}"))
                .h(32.0)
                .px(10.0)
                .center_y()
                .justify_between()
                .radius(6.0)
                .hover(p.hover)
                .press(p.act)
                .hover_group()
                .role("button")
                .label(l)
                .on_press_tx(move |s: &mut App, tx| run(s, tx))
                .child(label(l, sans(13.0, 400.0), p.ink))
                .child(label(k(keys), sans(12.0, 400.0), p.mute).group_color(p.hint)),
        );
    }
    c
}

fn empty_vault(v: V) -> El {
    let p = v.p;
    let path = v.s.vault.as_ref().map_or(String::new(), |x| crate::store::tilde(&x.path));
    col()
        .key("empty-vault")
        .max_w(360.0)
        .gap(8.0)
        .items_start()
        .child(label("No notes yet", sans(17.0, 600.0), p.ink))
        .child(text(md::pretty(&format!("Quire saves each note as a plain .md file in {path}."))).font(sans(13.0, 400.0).lh(20.0)).color(p.mute).wrap())
        .child(primary_button(p, "first-note", "Write a note", |s, tx| s.new_note(None, tx)).mt(12.0).help_keys([k(&["Mod", "N"])]))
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
