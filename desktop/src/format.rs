//! The Markdown toolbar's actions, as plain text edits. Each action looks at the text and the
//! selection, and gives back one replacement and the selection after it. The Android app has
//! the same rules.

use std::ops::Range;

use crate::inline::{link_dest, trimmed};
use crate::md::{self, Line, Tok, Token};

/// A toolbar action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fmt {
    Bold,
    Italic,
    Strike,
    Code,
    Link,
    Wiki,
    Heading,
    Bullet,
    Number,
    Task,
    Quote,
}

/// Replace `text[start..end]` with `insert`, then select `sel` (byte offsets in the new text).
#[derive(Debug, PartialEq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub insert: String,
    pub sel: (usize, usize),
}

pub fn apply(text: &str, a: usize, b: usize, f: Fmt) -> Edit {
    let (s, e) = (a.min(b).min(text.len()), a.max(b).min(text.len()));
    match f {
        Fmt::Bold => marks(text, s, e, "**", Tok::Bold),
        Fmt::Italic => marks(text, s, e, "*", Tok::Italic),
        Fmt::Strike => marks(text, s, e, "~~", Tok::Strike),
        Fmt::Code => code_block(text, s, e).unwrap_or_else(|| marks(text, s, e, "`", Tok::Code)),
        Fmt::Link => link(text, s, e),
        Fmt::Wiki => wiki(text, s, e),
        Fmt::Heading | Fmt::Bullet | Fmt::Number | Fmt::Task | Fmt::Quote => lines(text, s, e, f),
    }
}

/// A line that the selection touches, and what comes before its text: quote marks, spaces, and a
/// list marker with its task box or the marks of a heading.
struct Row<'a> {
    at: usize,
    ln: &'a str,
    line: Line,
    /// The end of the quote marks.
    quote: usize,
    /// The marker of a list or a heading, with the spaces after it.
    mark: Range<usize>,
    kind: Option<Fmt>,
    /// The level of a heading.
    level: usize,
}

impl<'a> Row<'a> {
    fn new(at: usize, ln: &'a str, line: Line) -> Row<'a> {
        let mut quote = 0;
        while let Some(n) = md::quote_prefix(&ln[quote..]) {
            quote += n;
        }
        let t = &ln[quote..];
        let start = ln.len() - t.trim_start().len();
        let mut row = Row { at, ln, line, quote, mark: start..start, kind: None, level: 0 };
        if line == Line::Text || md::is_hr(t) {
            // A year at the start of a line in a paragraph is no list number, and `- - -` is a rule.
        } else if let Some((level, r)) = md::heading_line(t) {
            (row.kind, row.level, row.mark.end) = (Some(Fmt::Heading), level, quote + r.start);
        } else if let Some(l) = md::list_line(t) {
            row.kind = Some(if l.task.is_some() { Fmt::Task } else if l.number.is_some() { Fmt::Number } else { Fmt::Bullet });
            row.mark.end = quote + l.text;
        }
        row
    }

    /// The places of words in the text: the cells of a table row, or the line after its marker.
    /// A line that marks would break has none.
    fn words(&self) -> Vec<Range<usize>> {
        let cells = match self.line {
            Line::Blank | Line::Fence | Line::Rule | Line::Image | Line::TableDelim => Vec::new(),
            Line::TableHead | Line::TableRow => md::table_cells(self.ln),
            _ => vec![self.mark.end..self.ln.len()],
        };
        cells.into_iter().map(|r| self.at + r.start..self.at + r.end).collect()
    }
}

fn rows(text: &str, s: usize, e: usize) -> Vec<Row<'_>> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut at = 0;
    for (ln, kind) in lines.iter().zip(md::line_kinds(&lines)) {
        if at > e {
            break;
        }
        if at + ln.len() >= s {
            out.push(Row::new(at, ln, kind));
        }
        at += ln.len() + 1;
    }
    out
}

/// The inline tokens in a part of the text, with their places in the whole text.
fn tokens(text: &str, r: Range<usize>) -> Vec<Token> {
    let mut out = md::inline_tokens(&text[r.clone()]);
    for t in out.iter_mut().flat_map(|t| [&mut t.range, &mut t.inner]) {
        *t = t.start + r.start..t.end + r.start;
    }
    out
}

/// The token of this kind that `r` is, or that has just `r` inside its marks. Other marks can
/// stand between them, as in `***word***`.
fn marked<'a>(tokens: &'a [Token], r: &Range<usize>, kind: Tok) -> Option<&'a Token> {
    let find = |from: fn(&Token) -> &Range<usize>, to: fn(&Token) -> &Range<usize>| {
        let mut at = r;
        while let Some(t) = tokens.iter().find(|t| from(t) == at && t.range != t.inner) {
            if t.kind == kind {
                return Some(t);
            }
            at = to(t);
        }
        None
    };
    find(|t| &t.range, |t| &t.inner).or_else(|| find(|t| &t.inner, |t| &t.range))
}

/// Whether the marks `m` stand on both sides of `r`. One `*` is italic, two are bold and three
/// are both.
fn between(text: &str, r: &Range<usize>, m: &str) -> bool {
    let b = text.as_bytes();
    let mark = |c: &&u8| **c == m.as_bytes()[0];
    let n = b[..r.start].iter().rev().take_while(mark).count().min(b[r.end..].iter().take_while(mark).count());
    if m == "*" { n % 2 == 1 } else { n >= m.len() }
}

/// Puts `m` on both sides of the selection, or takes it away when it is already there. Marks do
/// not go around spaces, list markers and line breaks, so each line gets its own.
fn marks(text: &str, s: usize, e: usize, m: &str, kind: Tok) -> Edit {
    let rows = rows(text, s, e);
    let code = rows.iter().all(|r| r.line == Line::Code);
    // Each part, and the marks that it has.
    let mut parts: Vec<(Range<usize>, Option<[Range<usize>; 2]>)> = Vec::new();
    for r in rows.iter().filter(|r| code || r.line != Line::Code).flat_map(Row::words) {
        let (a, b) = (r.start.max(s), r.end.min(e));
        let part = if a < b { trimmed(text, a..b) } else { continue };
        // Marks alone are no words.
        if text[part.clone()].chars().all(|c| "*_~`".contains(c)) {
            continue;
        }
        let own = marked(&tokens(text, r), &part, kind).map(|t| [t.range.start..t.inner.start, t.inner.end..t.range.end]);
        // Marks that Markdown does not read as a pair go too.
        let own = own.or_else(|| between(text, &part, m).then(|| [part.start - m.len()..part.start, part.end..part.end + m.len()]));
        parts.push((part, own));
    }
    let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
        return if s < e { Edit { start: s, end: s, insert: String::new(), sel: (s, e) } } else { caret(text, &rows[0], s, m, kind) };
    };
    let off = parts.iter().all(|p| p.1.is_some());
    let mut changes: Vec<(Range<usize>, String)> = Vec::new();
    for (r, own) in &parts {
        match own {
            Some(own) if off => changes.extend(own.iter().map(|m| (m.clone(), String::new()))),
            Some(_) => {}
            None => {
                let (open, close) = around(&text[r.clone()], m);
                changes.extend([(r.start..r.start, open), (r.end..r.end, close)]);
            }
        }
    }
    // The new place of `x`, with or without what goes in there.
    let place = |x: usize, with: bool| {
        let before = changes.iter().filter(|(r, _)| r.end <= x && (with || r.start < x));
        before.fold(x, |n, (r, new)| n + new.len() - r.len())
    };
    let sel = if parts.len() == 1 {
        // The same words stay selected.
        (place(first.0.start, true), place(first.0.end, false))
    } else {
        let end = last.1.as_ref().map_or(0, |m| m[1].end).max(last.0.end);
        (first.1.as_ref().map_or(usize::MAX, |m| m[0].start).min(first.0.start), place(end, true))
    };
    joined(text, &changes, sel)
}

/// Marks for the words to come. The second press takes them away, or ends the marked words.
fn caret(text: &str, row: &Row, at: usize, m: &str, kind: Tok) -> Edit {
    let n = m.len();
    // The marker of a list stays at the start of its line.
    let at = if row.kind.is_some() { at.max(row.at + row.mark.end) } else { at };
    if between(text, &(at..at), m) {
        return Edit { start: at - n, end: at + n, insert: String::new(), sel: (at - n, at - n) };
    }
    step_out(text, row, at, kind).unwrap_or_else(|| Edit { start: at, end: at, insert: m.repeat(2), sel: (at + n, at + n) })
}

/// The caret past the marks when it is at the end of marked words, as in `**word|**`. Spaces
/// before the marks go after them, because `**word **` is not bold.
fn step_out(text: &str, row: &Row, at: usize, kind: Tok) -> Option<Edit> {
    let ln = &text[row.at..row.at + row.ln.len()];
    let (before, after) = ln.split_at(at - row.at);
    let words = before.trim_end();
    let (marks, rest) = after.split_at(after.len() - after.trim_start_matches(['*', '_', '~', '`']).len());
    let insert = format!("{marks}{}", &before[words.len()..]);
    let (end, past) = (words.len(), words.len() + marks.len());
    let tokens = md::inline_tokens(&format!("{words}{insert}{rest}"));
    let t = tokens.iter().find(|t| t.kind == kind && t.inner.start < end && (end..past).contains(&t.inner.end))?;
    let to = if t.range.end == past { at + marks.len() } else { row.at + t.range.end };
    Some(Edit { start: row.at + end, end: at + marks.len(), insert, sel: (to, to) })
}

/// The changes, from first to last, as one edit.
fn joined(text: &str, changes: &[(Range<usize>, String)], sel: (usize, usize)) -> Edit {
    let start = changes.first().map_or(sel.0, |c| c.0.start);
    let mut end = start;
    let mut insert = String::new();
    for (r, new) in changes {
        insert.push_str(&text[end..r.start]);
        insert.push_str(new);
        end = r.end;
    }
    Edit { start, end, insert, sel }
}

/// The longest run of backticks in a text.
fn ticks(t: &str) -> usize {
    t.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

/// The marks for both sides of a text. Code with backticks in it needs more of them.
fn around(t: &str, m: &str) -> (String, String) {
    if m != "`" || !t.contains('`') {
        return (m.to_string(), m.to_string());
    }
    let run = "`".repeat(ticks(t) + 1);
    let pad = if t.starts_with('`') || t.ends_with('`') { " " } else { "" };
    (format!("{run}{pad}"), format!("{pad}{run}"))
}

/// A code block around the selected lines, or the lines of the selected code block without it.
/// None when the selection is a part of one line, which gets the marks of inline code.
fn code_block(text: &str, s: usize, e: usize) -> Option<Edit> {
    let sel = &text[s..e];
    let body = sel.trim_matches('\n');
    if body.is_empty() {
        return None;
    }
    let s = s + sel.len() - sel.trim_start_matches('\n').len();
    let e = s + body.len();
    // The spaces around the selection on its first and last line belong to the code.
    let (ls, le) = (text[..s].rfind('\n').map_or(0, |i| i + 1), text[e..].find('\n').map_or(text.len(), |i| e + i));
    let s = if text[ls..s].trim().is_empty() { ls } else { s };
    let e = if text[e..le].trim().is_empty() { le } else { e };
    if (s, e) == (ls, le) {
        if let Some(edit) = open_block(text, s, e) {
            return Some(edit);
        }
    }
    if !sel.contains('\n') {
        return None;
    }
    // Each fence needs a line of its own, and more marks than the code has.
    let body = &text[s..e];
    let fence = "`".repeat(3.max(ticks(body) + 1));
    let (before, after) = (if s == ls { "" } else { "\n" }, if e == le { "" } else { "\n" });
    let at = s + before.len() + fence.len() + 1;
    Some(Edit { start: s, end: e, insert: format!("{before}{fence}\n{body}\n{fence}{after}"), sel: (at, at + body.len()) })
}

/// A code block without its fences, when the whole lines from `s` to `e` are its code. The fences
/// can be in the selection too.
fn open_block(text: &str, s: usize, e: usize) -> Option<Edit> {
    let lines: Vec<&str> = text.split('\n').collect();
    let kinds = md::line_kinds(&lines);
    let (mut a, mut b) = (text[..s].matches('\n').count(), text[..e].matches('\n').count());
    if kinds[a] != Line::Fence {
        a = a.checked_sub(1)?;
        b += 1;
    }
    if a + 1 >= b || kinds[a] != Line::Fence || kinds.get(b) != Some(&Line::Fence) || kinds[a + 1..b].iter().any(|k| *k != Line::Code) {
        return None;
    }
    let start = md::line_start(text, a);
    let insert = lines[a + 1..b].join("\n");
    Some(Edit { start, end: md::line_start(text, b) + lines[b].len(), sel: (start, start + insert.len()), insert })
}

/// The selection without the spaces at its ends.
fn trim_selection(text: &str, s: usize, e: usize) -> (usize, usize) {
    let r = trimmed(text, s..e);
    if r.is_empty() { (s, s) } else { (r.start, r.end) }
}

/// A link with the selected words as its text, or with a selected web address as its address. For
/// a selection in a link, the text of that link alone.
fn link(text: &str, s: usize, e: usize) -> Edit {
    let (s, e) = trim_selection(text, s, e);
    let (a, b) = md::para_range(text, s);
    let last = md::line_start(text, b);
    let para = md::line_start(text, a)..text[last..].find('\n').map_or(text.len(), |i| last + i);
    // The words, the whole link, or a part of its address.
    let here = |t: &Token| t.kind == Tok::Link && (t.inner == (s..e) || t.range == (s..e) || (t.inner.end < s && e < t.range.end));
    if let Some(t) = tokens(text, para).into_iter().find(|t| s < e && here(t)) {
        let shown = &text[t.inner];
        let own = shown.replace("\\[", "[").replace("\\]", "]");
        let insert = if md::link_text(&own) == shown { own } else { shown.to_string() };
        return Edit { start: t.range.start, end: t.range.end, sel: (t.range.start, t.range.start + insert.len()), insert };
    }
    if s == e && text[..s].ends_with('[') && text[s..].starts_with("](") {
        if let Some((url, end)) = link_dest(text, s + 2) {
            let url = if url == "url" { String::new() } else { url };
            return Edit { start: s - 1, end, sel: (s - 1, s - 1 + url.len()), insert: url };
        }
    }
    let sel = &text[s..e];
    if md::is_address(sel) {
        return Edit { start: s, end: e, insert: format!("[]({})", md::address(sel)), sel: (s + 1, s + 1) };
    }
    let shown = md::link_text(sel);
    let url = s + 1 + shown.len() + 2;
    Edit { start: s, end: e, insert: format!("[{shown}](url)"), sel: if s == e { (s + 1, s + 1) } else { (url, url + 3) } }
}

fn wiki(text: &str, s: usize, e: usize) -> Edit {
    let (s, e) = trim_selection(text, s, e);
    let sel = &text[s..e];
    if text[..s].ends_with("[[") && text[e..].starts_with("]]") {
        return Edit { start: s - 2, end: e + 2, insert: sel.to_string(), sel: (s - 2, e - 2) };
    }
    if let Some(name) = sel.strip_prefix("[[").and_then(|t| t.strip_suffix("]]")) {
        return Edit { start: s, end: e, insert: name.to_string(), sel: (s, e - 4) };
    }
    Edit { start: s, end: e, insert: format!("[[{sel}]]"), sel: (s + 2, e + 2) }
}

/// Heading, lists, tasks and quotes work on whole lines: every line the selection touches. The
/// mark nearest to the text of a line changes, and an item keeps its indent.
fn lines(text: &str, s: usize, e: usize, f: Fmt) -> Edit {
    // A selection that ends at the start of a line leaves that line alone.
    let mut rows = rows(text, s, if e > s && text[..e].ends_with('\n') { e - 1 } else { e });
    let (ls, le) = (rows[0].at, rows.last().map_or(0, |r| r.at + r.ln.len()));
    let many = rows.len() > 1;
    rows.retain(|r| !many || !r.ln.trim().is_empty());
    let off = rows.iter().all(|r| if f == Fmt::Quote { r.quote > 0 } else { r.kind == Some(f) });
    // The last number at each open level.
    let mut counts: Vec<(usize, usize)> = Vec::new();
    let mut changes = Vec::new();
    for r in &rows {
        // A quote without another mark becomes the list or the heading.
        let marker = if r.kind.is_none() && r.quote > 0 { 0..r.mark.end } else { r.mark.clone() };
        let (old, new) = match f {
            Fmt::Quote if off => {
                let q = r.ln.find('>').unwrap_or(0);
                (q..q + 1 + usize::from(r.ln[q + 1..].starts_with([' ', '\t'])), String::new())
            }
            Fmt::Quote => (0..0, "> ".to_string()),
            Fmt::Heading => {
                // A heading has no indent. After three marks comes none.
                let next = if r.kind == Some(f) { (r.level + 1) % 4 } else { 1 };
                let start = if marker.start == 0 { 0 } else { r.quote };
                (start..marker.end, if next == 0 { String::new() } else { format!("{} ", "#".repeat(next)) })
            }
            _ if off => (marker, String::new()),
            Fmt::Number => {
                let level = md::level(&r.ln[r.quote..]);
                counts.retain(|c| c.0 <= level);
                if counts.last().is_none_or(|c| c.0 < level) {
                    counts.push((level, 0));
                }
                let n = counts.last_mut().map_or(1, |c| {
                    c.1 += 1;
                    c.1
                });
                (marker, format!("{n}. "))
            }
            Fmt::Task => (marker, "- [ ] ".to_string()),
            _ => (marker, "- ".to_string()),
        };
        changes.push((r.at + old.start..r.at + old.end, new));
    }
    let sel = match &changes[..] {
        // One line: the caret keeps its place in the line's text.
        [(r, new)] if !many => {
            let at = |x: usize| if x >= r.end { x.min(le) - r.len() + new.len() } else if x < r.start { x } else { r.start + new.len() };
            (at(s), at(e))
        }
        _ => (ls, changes.iter().fold(le, |n, (r, new)| n + new.len() - r.len())),
    };
    joined(text, &changes, sel)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text after the edit, with `|` at the selection's ends.
    fn run(text: &str, f: Fmt) -> String {
        let a = text.find('|').unwrap();
        let t2 = text.replacen('|', "", 1);
        let b = t2.find('|').unwrap_or(a);
        let t = t2.replacen('|', "", 1);
        let ed = apply(&t, a, b, f);
        let mut out = format!("{}{}{}", &t[..ed.start], ed.insert, &t[ed.end..]);
        let (x, y) = ed.sel;
        out.insert(y, '|');
        if x != y {
            out.insert(x, '|');
        }
        out
    }

    #[test]
    fn marks_wrap_and_unwrap() {
        assert_eq!(run("a |word| b", Fmt::Bold), "a **|word|** b");
        assert_eq!(run("a **|word|** b", Fmt::Bold), "a |word| b");
        assert_eq!(run("a |**word**| b", Fmt::Bold), "a |word| b");
        assert_eq!(run("a | b", Fmt::Bold), "a **|** b");
        assert_eq!(run("a |word| b", Fmt::Italic), "a *|word|* b");
        assert_eq!(run("a *|word|* b", Fmt::Italic), "a |word| b");
        assert_eq!(run("**|word|**", Fmt::Italic), "***|word|***", "italic inside bold adds a mark");
        assert_eq!(run("|x|", Fmt::Strike), "~~|x|~~");
        assert_eq!(run("run |ls| now", Fmt::Code), "run `|ls|` now");
        assert_eq!(run("Text\n|a\nb|", Fmt::Code), "Text\n```\n|a\nb|\n```");
    }

    #[test]
    fn links() {
        assert_eq!(run("see |docs|", Fmt::Link), "see [docs](|url|)");
        assert_eq!(run("|https://x.io|", Fmt::Link), "[|](https://x.io)");
        assert_eq!(run("|", Fmt::Link), "[|](url)");
        assert_eq!(run("|Plan|", Fmt::Wiki), "[[|Plan|]]");
        assert_eq!(run("[[|Plan|]]", Fmt::Wiki), "|Plan|");
    }

    #[test]
    fn lines_toggle() {
        assert_eq!(run("Ti|tle", Fmt::Heading), "# Ti|tle");
        assert_eq!(run("# Ti|tle", Fmt::Heading), "## Ti|tle");
        assert_eq!(run("### Ti|tle", Fmt::Heading), "Ti|tle");
        assert_eq!(run("|a\nb|", Fmt::Bullet), "|- a\n- b|");
        assert_eq!(run("|- a\n- b|", Fmt::Bullet), "|a\nb|");
        assert_eq!(run("|a\n\nb|", Fmt::Number), "|1. a\n\n2. b|");
        assert_eq!(run("|- a\n- b|", Fmt::Number), "|1. a\n2. b|");
        assert_eq!(run("bu|y milk", Fmt::Task), "- [ ] bu|y milk");
        assert_eq!(run("- [ ] bu|y milk", Fmt::Task), "bu|y milk");
        assert_eq!(run("- bu|y", Fmt::Task), "- [ ] bu|y");
        assert_eq!(run("|said\nthis|", Fmt::Quote), "|> said\n> this|");
        assert_eq!(run("one\n|two\n|three", Fmt::Bullet), "one\n- |two|\nthree", "a selection that ends at a line start leaves that line");
    }
}
