//! Markdown analysis shared by the editor, the preview, the panels and the MCP server.
//! It is a port of the design prototype's logic, so the results match it line for line.

use std::collections::BTreeMap;

pub use crate::inline::{Tok, Token, inline_tokens, inside, plain};
use crate::inline::{link_dest, scan, trimmed};

/// The file name of a note without its folder and without `.md`.
pub fn base(p: &str) -> &str {
    let name = p.rsplit('/').next().unwrap_or(p);
    strip_md(name)
}

/// The folder part of a note path, or an empty string for a root note.
pub fn dir(p: &str) -> &str {
    p.rfind('/').map_or("", |i| &p[..i])
}

pub fn join(d: &str, n: &str) -> String {
    if d.is_empty() { n.to_string() } else { format!("{d}/{n}") }
}

pub fn strip_md(p: &str) -> &str {
    // The third last byte can be inside a letter, as in "Møte". `split_at_checked` returns None there.
    match p.split_at_checked(p.len().saturating_sub(3)) {
        Some((name, ext)) if ext.eq_ignore_ascii_case(".md") => name,
        _ => p,
    }
}

/// Makes a name safe as a file name: path separators and colons become dashes.
pub fn clean_name(s: &str) -> String {
    s.chars().map(|c| if matches!(c, '\\' | '/' | ':') { '-' } else { c }).collect::<String>().trim().to_string()
}

/// Lowercased lookup from a note name (or a path without `.md`) to its path.
#[derive(Default, Clone)]
pub struct Names(BTreeMap<String, String>);

impl Names {
    pub fn build(files: &BTreeMap<String, String>) -> Names {
        let mut m = BTreeMap::new();
        for p in files.keys() {
            m.entry(base(p).to_lowercase()).or_insert_with(|| p.clone());
            m.insert(strip_md(p).to_lowercase(), p.clone());
        }
        Names(m)
    }
    /// The note that a link or a typed name opens. A `/` at the start means the notes folder
    /// itself, so a note with that name in another folder does not count.
    pub fn resolve(&self, name: &str) -> Option<&str> {
        let note = |n: &String| match n.strip_prefix('/') {
            Some(full) => self.0.get(full).filter(|p| strip_md(p).to_lowercase() == full),
            None => self.0.get(n),
        };
        spellings(name).iter().find_map(note).map(String::as_str)
    }
}

/// The names of notes, in lower case, that a link can mean: the words as they are, then the name
/// that Quire gives to a new note, then the name of that note on a phone. So `[[Idea.md]]` opens
/// `Idea.md`, `[[What: now]]` opens `What- now.md` and `[[Why?]]` opens `Why_.md`. A `/` at the
/// start stays.
fn spellings(target: &str) -> Vec<String> {
    let raw = target.trim().to_lowercase();
    let (dir, name) = crate::folders::split_path(&raw);
    let own = if raw.starts_with('/') { format!("/{}", join(&dir, &name)) } else { join(&dir, &name) };
    // The storage of a phone does not take these characters.
    let phone = own.replace(|c| matches!(c, '"' | '*' | ':' | '<' | '>' | '?' | '|' | '\\' | '\u{7f}') || c < ' ', "_");
    let mut all = vec![raw, own, phone];
    all.dedup();
    all
}

/// The target of a `[[link|alias]]`, and the rest with its `|`. In a table a `\` comes before the `|`.
fn split_link(inner: &str) -> (&str, &str) {
    let i = inner.find('|').unwrap_or(inner.len());
    inner.split_at(if i < inner.len() && inner[..i].ends_with('\\') { i - 1 } else { i })
}

/// The target of a `[[link|alias]]`, without the alias.
pub fn link_target(inner: &str) -> String {
    split_link(inner).0.trim().replace('\u{a0}', " ")
}

/// CSS `text-wrap: pretty` keeps a paragraph from ending on one word. Joining the last two
/// words with a no-break space has the same effect on the last line.
pub fn pretty(t: &str) -> String {
    let t = t.trim_end();
    last_space(t).map_or(t.to_string(), |i| format!("{}\u{a0}{}", &t[..i], &t[i + 1..]))
}

/// The space between the last two words of a text of three words or more.
pub fn last_space(t: &str) -> Option<usize> {
    let i = t.trim_end().rfind(' ')?;
    t[..i].trim_end().contains(' ').then_some(i)
}

// ---------- Line kinds (source highlighting and list continuation) ----------

/// A heading line, `## Title ##`: its level and the byte range of its text, without the marks and
/// the spaces around it. Up to three spaces can come before the marks.
pub fn heading_line(ln: &str) -> Option<(usize, std::ops::Range<usize>)> {
    let t = ln.trim_start_matches(' ');
    let level = t.bytes().take_while(|&c| c == b'#').count();
    let text = t[level..].trim_start();
    if ln.len() - t.len() > 3 || !(1..=6).contains(&level) || text.len() == t.len() - level {
        return None;
    }
    let start = ln.len() - text.len();
    let text = text.trim_end();
    // Marks at the end close the heading when a space comes before them, so `# C#` keeps its mark.
    let open = text.trim_end_matches('#');
    let text = if open.is_empty() || open.ends_with(char::is_whitespace) { open.trim_end() } else { text };
    Some((level, start..start + text.len()))
}

/// `^\s*([-*_])(\s*\1){2,}\s*$`
pub fn is_hr(ln: &str) -> bool {
    let t = ln.trim_start();
    let Some(m) = t.chars().next().filter(|c| matches!(c, '-' | '*' | '_')) else { return false };
    t.chars().all(|c| c == m || c.is_whitespace()) && t.chars().filter(|&c| c == m).count() >= 3
}

/// `^(\s*>+\s?)`: the length of the quote prefix.
pub fn quote_prefix(ln: &str) -> Option<usize> {
    let ws = ln.len() - ln.trim_start().len();
    let rest = &ln[ws..];
    let g = rest.bytes().take_while(|&c| c == b'>').count();
    if g == 0 {
        return None;
    }
    let mut end = ws + g;
    if let Some(c) = ln[end..].chars().next() {
        if c.is_whitespace() {
            end += c.len_utf8();
        }
    }
    Some(end)
}

/// A list line: `^(\s*)([-*+]|\d+[.)])(\s+)(\[[ xX]\]\s)?(.*)$`.
#[derive(Clone, Debug)]
pub struct ListLine {
    pub indent: usize,
    /// The marker's byte range.
    pub marker: std::ops::Range<usize>,
    /// The end of the spaces after the marker.
    pub after: usize,
    /// The task box `[ ] ` byte range, with one trailing space.
    pub task: Option<std::ops::Range<usize>>,
    pub done: bool,
    /// Where the item's text starts.
    pub text: usize,
    /// The number of an ordered marker and its closing `.` or `)`.
    pub number: Option<(u64, char)>,
}

pub fn list_line(ln: &str) -> Option<ListLine> {
    let b = ln.as_bytes();
    let indent = ln.len() - ln.trim_start().len();
    let mut i = indent;
    let start = i;
    let mut number = None;
    match b.get(i) {
        Some(b'-' | b'*' | b'+') => i += 1,
        Some(c) if c.is_ascii_digit() => {
            let j = scan(b, i, |x| x.is_ascii_digit());
            match b.get(j) {
                // CommonMark takes up to nine digits, so a phone number is text.
                Some(&p @ (b'.' | b')')) if j - i <= 9 => {
                    number = Some((ln[i..j].parse::<u64>().unwrap_or(0), p as char));
                    i = j + 1;
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    let marker = start..i;
    let sp = ln[i..].chars().take_while(|c| c.is_whitespace()).map(char::len_utf8).sum::<usize>();
    if sp == 0 {
        return None;
    }
    let after = i + sp;
    let mut task = None;
    let mut done = false;
    let mut text = after;
    if b.get(after) == Some(&b'[') && b.get(after + 2) == Some(&b']') {
        if let Some(&m) = b.get(after + 1) {
            if matches!(m, b' ' | b'x' | b'X') {
                if let Some(c) = ln[after + 3..].chars().next() {
                    if c.is_whitespace() {
                        task = Some(after..after + 3 + c.len_utf8());
                        done = m != b' ';
                        text = after + 3 + c.len_utf8();
                    }
                }
            }
        }
    }
    Some(ListLine { indent, marker, after, task, done, text, number })
}

/// The level of a line in a list. The design moves an item in for each two spaces, or for a tab.
pub fn level(ln: &str) -> usize {
    let ws = &ln[..ln.len() - ln.trim_start().len()];
    ws.chars().map(|c| if c == '\t' { 2 } else { 1 }).sum::<usize>() / 2
}

/// Numbers the ordered list that holds line `at` again, one step apart from its first item.
/// Only the items at the level of line `at` change. Each change is the byte range of an old
/// number in `text` and the new number, from first to last. The preview counts the same way.
pub fn renumber(text: &str, at: usize) -> Vec<(std::ops::Range<usize>, String)> {
    enum Part {
        Item(ListLine, u64),
        /// A blank line, or a line that belongs to an item.
        Inside,
        /// The list ends here.
        Stop,
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let kinds = line_kinds(&lines);
    let item = |i: usize| list_line(lines.get(i)?).filter(|_| kinds[i] == Line::Item);
    let Some(delim) = item(at).and_then(|l| l.number).map(|n| n.1) else { return Vec::new() };
    let my = level(lines[at]);
    let part = |i: usize| match kinds[i] {
        // Code is inside when its fence is, and a fence at the level of the list ends it.
        Line::Blank | Line::More | Line::Code => Part::Inside,
        _ if level(lines[i]) > my => Part::Inside,
        _ if level(lines[i]) < my => Part::Stop,
        _ => match item(i) {
            Some(l) if l.number.is_some_and(|n| n.1 == delim) => {
                let n = l.number.map_or(0, |n| n.0);
                Part::Item(l, n)
            }
            _ => Part::Stop,
        },
    };
    let mut first = at;
    for i in (0..at).rev() {
        match part(i) {
            Part::Item(..) => first = i,
            Part::Inside => {}
            Part::Stop => break,
        }
    }
    let mut out = Vec::new();
    let mut start = lines[..first].iter().map(|l| l.len() + 1).sum::<usize>();
    let mut want = None;
    for (i, l) in lines.iter().enumerate().skip(first) {
        match part(i) {
            Part::Item(x, num) => {
                let n = want.unwrap_or(num);
                want = Some(n + 1);
                if num != n {
                    out.push((start + x.marker.start..start + x.marker.end - 1, n.to_string()));
                }
            }
            Part::Inside => {}
            Part::Stop => break,
        }
        start += l.len() + 1;
    }
    out
}

/// The list line at byte `at` of a note. None when the line is no list item: a rule such as
/// `- - -`, a line of code, or a year at the start of a line in a paragraph.
pub fn item_at(text: &str, at: usize) -> Option<ListLine> {
    let lines: Vec<&str> = text.split('\n').collect();
    let i = text[..at].matches('\n').count();
    list_line(lines[i]).filter(|_| line_kinds(&lines)[i] == Line::Item)
}

// ---------- Lines ----------

/// What a line of a note is. Code, tables and the text of a list item depend on the lines above,
/// so the editor, the preview and the document facts all ask `line_kinds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Line {
    Blank,
    /// The marks that start or end a code block.
    Fence,
    Code,
    Heading,
    Rule,
    Image,
    Quote,
    /// The first line of a list item.
    Item,
    /// A line under a list item that belongs to its text, indented or not.
    More,
    TableHead,
    TableDelim,
    TableRow,
    /// A line of a paragraph.
    Text,
}

/// The fence that started a code block: its mark, how many of them, and the columns before them.
struct Fence {
    mark: u8,
    len: usize,
    indent: usize,
}

/// The fence that a line starts, three or more of one mark. With a backtick later on the line it
/// is inline code, as in "```npm i``` installs".
fn fence_open(ln: &str) -> Option<Fence> {
    let t = ln.trim_start();
    let mark = t.bytes().next().filter(|c| matches!(c, b'`' | b'~'))?;
    let len = t.bytes().take_while(|&c| c == mark).count();
    if len < 3 || (mark == b'`' && t[len..].contains('`')) {
        return None;
    }
    Some(Fence { mark, len, indent: columns(&ln[..ln.len() - t.len()]) })
}

impl Fence {
    /// Whether a line ends the code block: the same mark, at least as many, and no text.
    fn closes(&self, ln: &str) -> bool {
        let t = ln.trim();
        t.len() >= self.len && t.bytes().all(|c| c == self.mark)
    }
}

/// The width of a text at the start of a line, with a tab stop each four columns.
fn columns(s: &str) -> usize {
    s.chars().fold(0, |n, c| if c == '\t' { n + 4 - n % 4 } else { n + 1 })
}

/// A line of code without the spaces that its fence has before it too.
fn unindent(ln: &str, cols: usize) -> &str {
    let end = ln.char_indices().find(|&(i, c)| !matches!(c, ' ' | '\t') || columns(&ln[..i]) >= cols);
    end.map_or("", |(i, _)| &ln[i..])
}

/// The kind of each line, and the fence of a code block that has no end.
fn scan_lines(lines: &[&str]) -> (Vec<Line>, Option<Fence>) {
    let mut out = Vec::with_capacity(lines.len());
    let mut fence: Option<Fence> = None;
    // The level of the first line of the paragraph above.
    let mut para = 0;
    while let Some(&ln) = lines.get(out.len()) {
        let last = out.last().copied();
        if let Some(f) = &fence {
            let end = f.closes(ln);
            out.push(if end { Line::Fence } else { Line::Code });
            if end {
                fence = None;
            }
            continue;
        }
        let kind = if ln.trim_start().is_empty() {
            Line::Blank
        } else if let Some(f) = fence_open(ln) {
            fence = Some(f);
            Line::Fence
        } else if heading_line(ln).is_some() {
            Line::Heading
        } else if is_hr(ln) {
            Line::Rule
        } else if image_line(ln).is_some() {
            Line::Image
        } else if ln.trim_start().starts_with('>') {
            Line::Quote
        } else if let Some(l) = list_line(ln).filter(|l| last != Some(Line::Text) || level(ln) < para || l.number.is_none_or(|n| n.0 == 1)) {
            // Under the lines of a paragraph only 1 starts a list, as in CommonMark, so a line that
            // starts with "2026." or "17. mai" stays text.
            // The code block of an item can start right after its marker.
            fence = item_fence(ln, &l);
            Line::Item
        } else if table_at(lines, out.len()).is_some() {
            out.extend([Line::TableHead, Line::TableDelim]);
            while table_row_at(lines, out.len()) {
                out.push(Line::TableRow);
            }
            continue;
        } else if matches!(last, Some(Line::Item | Line::More)) {
            Line::More
        } else {
            if last != Some(Line::Text) {
                para = level(ln);
            }
            Line::Text
        };
        out.push(kind);
    }
    (out, fence)
}

/// The fence that follows the marker of a list item, as in "- ```js".
fn item_fence(ln: &str, l: &ListLine) -> Option<Fence> {
    fence_open(&ln[l.text..]).map(|f| Fence { indent: columns(&ln[..l.text]), ..f })
}

/// The kind of each line of a note.
pub fn line_kinds(lines: &[&str]) -> Vec<Line> {
    scan_lines(lines).0
}

/// Whether byte `at` is inside a code block. On a fence, the side that the code is on counts.
pub fn in_code(text: &str, at: usize) -> bool {
    let before: Vec<&str> = text.get(..at).unwrap_or(text).split('\n').collect();
    scan_lines(&before).1.is_some()
}

// ---------- Tables (GitHub Flavored Markdown) ----------

/// The alignment of a table column, from the colons in its delimiter cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Whether the byte at `i` comes after an odd number of backslashes.
fn escaped(b: &[u8], i: usize) -> bool {
    b[..i].iter().rev().take_while(|&&c| c == b'\\').count() % 2 == 1
}

/// The byte offsets of the pipes that split a table row. `\|` is a pipe in the text.
pub fn table_pipes(ln: &str) -> Vec<usize> {
    let b = ln.as_bytes();
    (0..b.len()).filter(|&i| b[i] == b'|' && !escaped(b, i)).collect()
}

/// The cells of a table row, as byte ranges without the spaces around them. A pipe at the start
/// or at the end of the line is a border, not a cell.
pub fn table_cells(ln: &str) -> Vec<std::ops::Range<usize>> {
    let b = ln.as_bytes();
    let mut start = ln.len() - ln.trim_start().len();
    let mut end = ln.trim_end().len();
    if start < end && b[start] == b'|' {
        start += 1;
    }
    if end > start && b[end - 1] == b'|' && !escaped(b, end - 1) {
        end -= 1;
    }
    let mut out = Vec::new();
    let mut a = start;
    for i in start..end {
        if b[i] == b'|' && !escaped(b, i) {
            out.push(trimmed(ln, a..i));
            a = i + 1;
        }
    }
    out.push(trimmed(ln, a..end));
    out
}

/// The column alignments of a delimiter row such as `| :--- | :---: | ---: |`, or None when the
/// line is no delimiter row.
pub fn table_delim(ln: &str) -> Option<Vec<Align>> {
    if !ln.contains('|') {
        return None;
    }
    table_cells(ln)
        .into_iter()
        .map(|r| {
            let c = &ln[r];
            let (left, rest) = c.strip_prefix(':').map_or((false, c), |r| (true, r));
            let (right, dashes) = rest.strip_suffix(':').map_or((false, rest), |r| (true, r));
            if dashes.is_empty() || !dashes.bytes().all(|x| x == b'-') {
                return None;
            }
            Some(match (left, right) {
                (true, true) => Align::Center,
                (false, true) => Align::Right,
                _ => Align::Left,
            })
        })
        .collect()
}

/// The column alignments when a table starts at line `i`: a row with a pipe, then a delimiter
/// row with the same number of cells.
fn table_at(lines: &[&str], i: usize) -> Option<Vec<Align>> {
    let head = lines[i];
    if is_block_start(head) || table_pipes(head).is_empty() {
        return None;
    }
    let align = table_delim(lines.get(i + 1)?)?;
    (table_cells(head).len() == align.len()).then_some(align)
}

/// Whether line `i` is a table row: not blank, and no start of another block.
fn table_row_at(lines: &[&str], i: usize) -> bool {
    i < lines.len() && !lines[i].trim().is_empty() && !is_block_start(lines[i])
}

/// The text of each cell in a row, with `\|` as `|`, as many cells as the table has columns.
fn row_cells(ln: &str, n: usize) -> Vec<String> {
    let mut cells: Vec<String> = table_cells(ln).into_iter().take(n).map(|r| ln[r].replace("\\|", "|")).collect();
    cells.resize(n, String::new());
    cells
}

// ---------- Document facts ----------

#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub level: usize,
    pub text: String,
    pub line: usize,
}

pub fn headings(text: &str) -> Vec<Heading> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    for (i, kind) in line_kinds(&lines).into_iter().enumerate() {
        let Some((level, r)) = heading_line(lines[i]).filter(|(_, r)| kind == Line::Heading && !r.is_empty()) else { continue };
        out.push(Heading { level, text: plain(&lines[i][r]), line: i });
    }
    out
}

/// The lines of a note that are in no code block.
fn text_lines(t: &str) -> Vec<&str> {
    let lines: Vec<&str> = t.split('\n').collect();
    let kinds = line_kinds(&lines);
    lines.into_iter().zip(kinds).filter(|(_, k)| !matches!(k, Line::Fence | Line::Code)).map(|(l, _)| l).collect()
}

/// Every `#tag` in a note, lowercased and once each. The preview draws the same ones as tags.
pub fn note_tags(text: &str) -> Vec<String> {
    #[cfg(test)]
    crate::speed_tests::ran("note_tags");
    let mut seen: Vec<String> = Vec::new();
    if !text.contains('#') {
        return seen;
    }
    for ln in text_lines(text).into_iter().filter(|l| l.contains('#')) {
        for t in inline_tokens(ln).into_iter().filter(|t| t.kind == Tok::Tag) {
            let tag = t.url.to_lowercase();
            if !seen.contains(&tag) {
                seen.push(tag);
            }
        }
    }
    seen
}

/// The tags across all notes, from the tags of each note, with the number of notes using each.
/// The most used tag comes first.
pub fn tags<'a>(each: impl Iterator<Item = &'a Vec<String>>) -> Vec<(String, usize)> {
    let mut m: BTreeMap<&str, usize> = BTreeMap::new();
    for tag in each.flatten() {
        *m.entry(tag).or_default() += 1;
    }
    let mut v: Vec<(String, usize)> = m.into_iter().map(|(t, n)| (t.to_string(), n)).collect();
    v.sort_by_cached_key(|(tag, n)| (std::cmp::Reverse(*n), crate::order::key(tag)));
    v
}

/// The `[[...]]` links in a text, as inner text.
pub fn wiki_links(text: &str) -> Vec<&str> {
    wiki_ranges(text).into_iter().map(|r| &text[r]).collect()
}

/// Where the inner texts of the `[[...]]` links are.
fn wiki_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut off = 0;
    while let Some(a) = rest.find("[[") {
        let after = &rest[a + 2..];
        let end = after.find(|c| c == ']' || c == '\n');
        match end {
            Some(e) if e > 0 && after[e..].starts_with("]]") => {
                out.push(off + a + 2..off + a + 2 + e);
                let adv = a + 2 + e + 2;
                off += adv;
                rest = &rest[adv..];
            }
            _ => {
                off += a + 2;
                rest = &rest[a + 2..];
            }
        }
    }
    out
}

/// The names that each link in a note can mean (`spellings`).
pub fn note_links(text: &str) -> Vec<String> {
    #[cfg(test)]
    crate::speed_tests::ran("note_links");
    wiki_links(text).into_iter().flat_map(|x| spellings(&link_target(x))).collect()
}

/// Notes that link to `active`, with the number of links in each.
pub fn backlinks(files: &BTreeMap<String, String>, active: &str) -> Vec<(String, usize)> {
    let each: Vec<(&String, Vec<String>)> = files.iter().map(|(p, t)| (p, note_links(t))).collect();
    linked_from(each.iter().map(|(p, l)| (*p, l)), active)
}

/// `backlinks` from the links of each note (`note_links`).
pub fn linked_from<'a>(each: impl Iterator<Item = (&'a String, &'a Vec<String>)>, active: &str) -> Vec<(String, usize)> {
    let b = base(active).to_lowercase();
    let full = strip_md(active).to_lowercase();
    let mut out = Vec::new();
    for (p, links) in each.filter(|(p, _)| *p != active) {
        let n = links.iter().filter(|t| **t == b || t.strip_prefix('/').unwrap_or(t) == full).count();
        if n > 0 {
            out.push((p.clone(), n));
        }
    }
    out
}

/// Counts words as the prototype does: letter or number runs, code blocks left out.
pub fn words(t: &str) -> usize {
    text_lines(t).into_iter().map(line_words).sum()
}

fn line_words(ln: &str) -> usize {
    let mut n = 0;
    let mut in_word = false;
    for c in ln.chars() {
        let starts = c.is_alphanumeric();
        let cont = starts || c == '\'' || c == '’' || c == '-';
        if in_word {
            if !cont {
                in_word = false;
            }
        } else if starts {
            in_word = true;
            n += 1;
        }
    }
    n
}

/// The paragraph (run of non-blank lines) around byte `pos`, as first and last line index.
pub fn para_range(text: &str, pos: usize) -> (usize, usize) {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut li = 0;
    let mut acc = 0;
    while li < lines.len() - 1 {
        if pos <= acc + lines[li].len() {
            break;
        }
        acc += lines[li].len() + 1;
        li += 1;
    }
    if lines[li].trim().is_empty() {
        return (li, li);
    }
    let (mut a, mut b) = (li, li);
    while a > 0 && !lines[a - 1].trim().is_empty() {
        a -= 1;
    }
    while b < lines.len() - 1 && !lines[b + 1].trim().is_empty() {
        b += 1;
    }
    (a, b)
}

/// Fuzzy match of `q` in `s`: a score and the matched character indices.
pub fn fuzzy(q: &str, s: &str) -> Option<(f32, Vec<usize>)> {
    let ql: Vec<char> = q.to_lowercase().chars().collect();
    let sl: Vec<char> = s.to_lowercase().chars().collect();
    if ql.is_empty() {
        return Some((0.0, vec![]));
    }
    let slen = s.chars().count() as f32;
    if let Some(sub) = sl.windows(ql.len()).position(|w| w == ql.as_slice()) {
        let idx = (sub..sub + ql.len()).collect();
        let score = 1000.0 - sub as f32 * 2.0 - slen * 0.1 + if sub == 0 { 50.0 } else { 0.0 };
        return Some((score, idx));
    }
    let (mut j, mut prev, mut score) = (0usize, -2i64, 0.0f32);
    let mut idx = Vec::new();
    for (i, &c) in sl.iter().enumerate() {
        if j >= ql.len() {
            break;
        }
        if c == ql[j] {
            idx.push(i);
            let boundary = i == 0 || matches!(sl[i - 1], ' ' | '\t' | '/' | '_' | '-');
            score += if i as i64 == prev + 1 { 4.0 } else { 1.0 } + if boundary { 3.0 } else { 0.0 };
            prev = i as i64;
            j += 1;
        }
    }
    (j == ql.len()).then_some((score, idx))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub line: usize,
    /// Byte offset of the match in its line.
    pub col: usize,
    /// Byte offset of the match in the note.
    pub pos: usize,
    /// The length of the match in bytes. It can differ from the length of the query.
    pub len: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchResult {
    pub path: String,
    /// The first matches, `HITS` at most. A common letter has a million in a large folder.
    pub hits: Vec<Hit>,
    /// The number of all matches.
    pub count: usize,
    pub name_hit: bool,
}

/// How many matches of a note a result holds.
const HITS: usize = 5;

/// Case-insensitive full-text search, sorted as the prototype sorts.
pub fn search(files: &BTreeMap<String, String>, q: &str) -> Vec<SearchResult> {
    let ql = q.to_lowercase();
    by_rank(files.iter().filter_map(|(p, t)| search_note(p, t, &t.to_lowercase(), &ql)).collect())
}

/// The result of one note, or `None` without a match. `low` is its text in lower case, and `ql`
/// is the query in lower case.
pub fn search_note(path: &str, text: &str, low: &str, ql: &str) -> Option<SearchResult> {
    // A locked note's text is sealed, so search has nothing to find in it. A query with a line
    // break, from a paste, is in no line.
    if ql.is_empty() || text.starts_with(crate::lock::MAGIC) {
        return None;
    }
    let count = if ql.contains('\n') { 0 } else { low.matches(ql).count() };
    let mut hits = Vec::new();
    let mut off = 0;
    for (line, (ln, low)) in text.split('\n').zip(low.split('\n')).enumerate() {
        if hits.len() == count.min(HITS) {
            break;
        }
        for (at, _) in low.match_indices(ql).take(HITS - hits.len()) {
            let (col, len) = place(ln, at, ql.len());
            hits.push(Hit { line, col, pos: off + col, len });
        }
        off += ln.len() + 1;
    }
    let name_hit = base(path).to_lowercase().contains(ql);
    (count > 0 || name_hit).then(|| SearchResult { path: path.to_string(), hits, count, name_hit })
}

/// Where the `len` bytes at `at` in the lower case of `line` are in `line`: the offset and the
/// length. A letter can have another length in lower case, such as `ẞ` with 3 bytes and `ß` with 2.
fn place(line: &str, at: usize, len: usize) -> (usize, usize) {
    if line.is_ascii() {
        return (at, len);
    }
    let (mut low, mut start, mut end) = (0, None, 0);
    for (i, c) in line.char_indices() {
        if low >= at + len {
            break;
        }
        low += c.to_lowercase().map(char::len_utf8).sum::<usize>();
        if low > at {
            start.get_or_insert(i);
        }
        end = i + c.len_utf8();
    }
    let start = start.unwrap_or(end);
    (start, end - start)
}

/// Notes with the query in the name come first, then the most matches.
pub fn by_rank(mut results: Vec<SearchResult>) -> Vec<SearchResult> {
    results.sort_by_cached_key(|r| (std::cmp::Reverse((r.name_hit, r.count)), crate::order::key(&r.path)));
    results
}

/// Line index and byte offset of the line start for byte `pos`.
pub fn line_col(text: &str, pos: usize) -> (usize, usize) {
    let pos = pos.min(text.len());
    let mut line = 0;
    let mut ls = 0;
    for (i, b) in text.as_bytes()[..pos].iter().enumerate() {
        if *b == b'\n' {
            line += 1;
            ls = i + 1;
        }
    }
    (line, ls)
}

/// Byte offset where line `line` starts.
pub fn line_start(text: &str, line: usize) -> usize {
    let mut pos = 0;
    for _ in 0..line {
        match text[pos..].find('\n') {
            Some(n) => pos += n + 1,
            None => break,
        }
    }
    pos
}

/// Flips the first task box on line `line`.
pub fn toggle_task(text: &str, line: usize) -> String {
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if let Some(l) = lines.get_mut(line) {
        if let Some(i) = l.find('[') {
            let b = l.as_bytes();
            if b.get(i + 2) == Some(&b']') {
                match b.get(i + 1) {
                    Some(b' ') => l.replace_range(i + 1..i + 2, "x"),
                    Some(b'x' | b'X') => l.replace_range(i + 1..i + 2, " "),
                    _ => {}
                }
            }
        }
    }
    lines.join("\n")
}

/// Rewrites the target of each `[[link]]` and `[[link|alias]]` that `f` gives a new target for.
fn map_links(text: &str, f: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for r in wiki_ranges(text) {
        let inner = &text[r.clone()];
        let Some(new) = f(&link_target(inner)) else { continue };
        out.push_str(&text[at..r.start]);
        out.push_str(&new);
        out.push_str(split_link(inner).1);
        at = r.end;
    }
    out.push_str(&text[at..]);
    out
}

/// The notes whose links change when the note at `from` gets the path `to`, with their new
/// text. `before` and `after` are the name lookups around the change. A link that pointed to the
/// note still points to it: with the name, or with the path when the link had one or when
/// another note takes the name. A link to another note with the same name stays as it is.
pub fn relink(files: &BTreeMap<String, String>, before: &Names, after: &Names, from: &str, to: &str) -> Vec<(String, String)> {
    let renamed = base(from) != base(to);
    let name_finds_it = after.resolve(base(to)) == Some(to);
    let new = |t: &str| {
        if before.resolve(t) != Some(from) || (!renamed && after.resolve(t) == Some(to)) {
            return None;
        }
        Some(if t.contains('/') || !name_finds_it { strip_md(to) } else { base(to) }.to_string())
    };
    files.iter().map(|(p, t)| (p, map_links(t, new), t)).filter(|(_, n, t)| n != *t).map(|(p, n, _)| (p.clone(), n)).collect()
}

// ---------- Preview blocks ----------

#[derive(Clone, Debug, Hash)]
pub struct Item {
    pub level: usize,
    pub marker: String,
    pub task: bool,
    pub done: bool,
    pub text: String,
    pub line: usize,
}

#[derive(Clone, Debug, Hash)]
pub enum Block {
    /// A line of nothing but images.
    Image { line: usize, images: Vec<Img> },
    Pre { line: usize, text: String },
    Heading { line: usize, level: usize, index: usize, text: String },
    Rule,
    Quote { line: usize, text: String },
    List { line: usize, items: Vec<Item> },
    /// A table: the alignment of each column, the header cells and the body rows. Each row has
    /// one cell for each column.
    Table { line: usize, align: Vec<Align>, head: Vec<String>, rows: Vec<Vec<String>> },
    Para { line: usize, text: String },
}

fn is_list(l: &str) -> bool {
    list_line(l).is_some()
}

fn is_block_start(l: &str) -> bool {
    fence_open(l).is_some() || heading_line(l).is_some() || l.trim_start().starts_with('>') || is_list(l) || is_hr(l) || image_line(l).is_some()
}

/// The file types the preview shows as images, and that sync carries next to the notes.
pub const IMAGE_EXT: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif"];

/// Whether a path names an image file, by its extension.
pub fn is_image(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, e)| IMAGE_EXT.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// An image in a note: `![alt](src)`, or `![[name]]` as other Markdown apps write an embed.
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Img {
    pub alt: String,
    pub src: String,
    /// Written as `![[name]]`: `src` is a file name to find anywhere in the folder.
    pub embed: bool,
}

/// The images of a line that holds only images, with spaces between them.
pub fn image_line(l: &str) -> Option<Vec<Img>> {
    let mut rest = l.trim();
    if !rest.starts_with("![") {
        return None;
    }
    let mut out = Vec::new();
    while !rest.is_empty() {
        let (img, used) = image_at(rest)?;
        out.push(img);
        rest = rest[used..].trim_start();
    }
    Some(out)
}

/// One image at the start of `s`, and how many bytes it takes.
pub fn image_at(s: &str) -> Option<(Img, usize)> {
    if let Some(inner) = s.strip_prefix("![[") {
        let end = inner.find("]]")?;
        let name = inner[..end].split('|').next().unwrap_or("").trim();
        if name.is_empty() || !is_image(name) {
            return None;
        }
        let alt = name.rsplit('/').next().unwrap_or(name);
        let alt = alt.rsplit_once('.').map_or(alt, |(b, _)| b).to_string();
        return Some((Img { alt, src: name.to_string(), embed: true }, 3 + end + 2));
    }
    let inner = s.strip_prefix("![")?;
    let close = inner.find("](")?;
    let alt = &inner[..close];
    if alt.contains(['[', ']', '\n']) {
        return None;
    }
    let from = 2 + close + 2;
    // A path with spaces is no Markdown address, but the picture shows all the same.
    let (src, end) = link_dest(s, from).or_else(|| s[from..].find(')').map(|n| (s[from..from + n].trim().to_string(), from + n + 1)))?;
    if src.is_empty() {
        return None;
    }
    // A path can have `%20` and other escapes. A web address keeps them.
    let src = if src.contains("://") { src } else { percent_decode(&src) };
    Some((Img { alt: alt.to_string(), src, embed: false }, end))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() {
            let hexval = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
            out.push(hexval(b[i + 1]) * 16 + hexval(b[i + 2]));
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// A path for a Markdown link: spaces and the characters that end a link become escapes.
pub fn link_path(p: &str) -> String {
    let mut out = String::with_capacity(p.len());
    for c in p.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            _ => out.push(c),
        }
    }
    out
}

/// One web address and nothing else.
pub fn is_address(s: &str) -> bool {
    (s.starts_with("https://") || s.starts_with("http://")) && s.len() > 8 && !s.chars().any(char::is_whitespace)
}

/// A web address for the `(…)` of a link. One that a link would cut short goes in `<…>`.
pub fn address(url: &str) -> String {
    if link_dest(&format!("{url})"), 0).is_some_and(|(u, end)| u == url && end == url.len() + 1) {
        return url.to_string();
    }
    format!("<{}>", url.replace('\\', "%5C").replace('<', "%3C").replace('>', "%3E"))
}

/// A text for the `[…]` of a link. Brackets and a last backslash that would break the link get a
/// backslash.
pub fn link_text(t: &str) -> String {
    let link = format!("[{t}](u)");
    if inline_tokens(&link).first().is_some_and(|x| x.kind == Tok::Link && x.range.len() == link.len()) {
        return t.to_string();
    }
    let end = if escaped(t.as_bytes(), t.len()) { "\\" } else { "" };
    t.replace('[', "\\[").replace(']', "\\]") + end
}

/// `to` written relative to the folder `from_dir`, both relative to the notes folder, with
/// `../` to go up.
pub fn relative(from_dir: &str, to: &str) -> String {
    let a: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let b: Vec<&str> = to.split('/').filter(|s| !s.is_empty()).collect();
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<&str> = vec![".."; a.len() - same];
    parts.extend(&b[same..]);
    parts.join("/")
}

/// `rel` inside the folder `dir`, with `.` and `..` resolved. None when it leaves the notes
/// folder.
pub fn resolve(dir: &str, rel: &str) -> Option<String> {
    let mut parts: Vec<&str> = if rel.starts_with('/') { Vec::new() } else { dir.split('/').filter(|s| !s.is_empty()).collect() };
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

/// Splits a note into preview blocks, as the prototype's `renderPreview` does.
/// The lines of a paragraph, a quote or a list item as the preview shows them: each line on its
/// own line, as in the source. Spaces around a line go. A `\` or two spaces that end a line mark
/// a line break in Markdown, and the line breaks anyway, so the mark goes too. A `\` at the end
/// of the last line stays, as Markdown keeps it.
fn join_lines(lines: &[&str]) -> String {
    let n = lines.len();
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        let mut t = l.trim();
        if i + 1 < n {
            if let Some(s) = t.strip_suffix('\\').filter(|s| !s.ends_with('\\')) {
                t = s.trim_end();
            }
        }
        if i > 0 {
            out.push('\n');
        }
        out.push_str(t);
    }
    out
}

pub fn blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.split('\n').collect();
    let kinds = line_kinds(&lines);
    // The first line at or after `i` of another kind.
    let end = |i: usize, kind: Line| i + kinds[i..].iter().take_while(|&&k| k == kind).count();
    let mut out = Vec::new();
    let mut i = 0;
    let mut hi = 0;
    // The open numbered lists: the level, the mark after the number, and the last number. A list
    // counts on from its first number, the way CommonMark does, so `1. 1. 1.` shows as 1, 2 and 3.
    let mut lists: Vec<(usize, char, u64)> = Vec::new();
    while i < lines.len() {
        let ln = lines[i];
        let start = i;
        i += 1;
        // A blank line ends no list, and neither does a block that is indented under an item.
        if !matches!(kinds[start], Line::Blank | Line::Item) {
            lists.retain(|l| l.0 < level(ln));
        }
        match kinds[start] {
            Line::Blank => {}
            Line::Fence => {
                let to = end(i, Line::Code);
                out.push(code_block(start, &lines[i..to], fence_open(ln)));
                // The line after the code is its closing fence, or there is none.
                i = to + 1;
            }
            Line::Heading => {
                let Some((h, r)) = heading_line(ln) else { continue };
                out.push(Block::Heading { line: start, level: h.min(3), index: hi, text: ln[r.clone()].to_string() });
                // The outline leaves an empty heading out.
                hi += usize::from(!r.is_empty());
            }
            Line::Rule => out.push(Block::Rule),
            Line::Image => out.push(Block::Image { line: start, images: image_line(ln).unwrap_or_default() }),
            Line::Quote => {
                i = end(start, Line::Quote);
                let own: Vec<&str> = lines[start..i].iter().map(|l| &l[quote_prefix(l).unwrap_or(0)..]).collect();
                out.push(Block::Quote { line: start, text: join_lines(&own) });
            }
            Line::Item => {
                let mut items = Vec::new();
                let mut fence = None;
                i = start;
                while fence.is_none() && kinds.get(i) == Some(&Line::Item) {
                    let raw = lines[i];
                    let Some(l) = list_line(raw) else { break };
                    let line = i;
                    fence = item_fence(raw, &l);
                    let to = end(i + 1, Line::More);
                    let own: Vec<&str> = std::iter::once(if fence.is_some() { "" } else { &raw[l.text..] }).chain(lines[i + 1..to].iter().copied()).collect();
                    i = to;
                    let level = level(raw);
                    // An item ends the deeper lists, and a list of another type at its own level.
                    lists.retain(|x| x.0 < level || (x.0 == level && Some(x.1) == l.number.map(|n| n.1)));
                    let marker = match l.number {
                        Some((n, delim)) => {
                            let shown = match lists.last_mut() {
                                Some(x) if x.0 == level => {
                                    x.2 += 1;
                                    x.2
                                }
                                _ => {
                                    lists.push((level, delim, n));
                                    n
                                }
                            };
                            format!("{shown}{delim}")
                        }
                        None => raw[l.marker.clone()].to_string(),
                    };
                    items.push(Item { level, marker, task: l.task.is_some(), done: l.done, text: join_lines(&own), line });
                }
                out.push(Block::List { line: start, items });
                // The code block that starts after the marker of the last item.
                if fence.is_some() {
                    let to = end(i, Line::Code);
                    out.push(code_block(i, &lines[i..to], fence));
                    i = to + 1;
                }
            }
            Line::TableHead => {
                let align = table_at(&lines, start).unwrap_or_default();
                let n = align.len();
                i = end(start + 2, Line::TableRow);
                let rows = lines[start + 2..i].iter().map(|l| row_cells(l, n)).collect();
                out.push(Block::Table { line: start, head: row_cells(ln, n), align, rows });
            }
            // Every other line is text.
            kind => {
                i = end(start, kind);
                out.push(Block::Para { line: start, text: join_lines(&lines[start..i]) });
            }
        }
    }
    out
}

/// A code block without the indent of its fence.
fn code_block(line: usize, code: &[&str], fence: Option<Fence>) -> Block {
    let cols = fence.map_or(0, |f| f.indent);
    Block::Pre { line, text: code.iter().map(|l| unindent(l, cols)).collect::<Vec<_>>().join("\n") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, q: &str) -> SearchResult {
        search(&BTreeMap::from([("Notat.md".to_string(), text.to_string())]), q).pop().unwrap_or_else(|| panic!("{q} is not in {text}"))
    }

    #[test]
    fn a_search_gives_the_place_of_each_match() {
        let t = "# Blåbær\n\nEn 🙂 BLÅBÆR og blåbær.\nÅ";
        let r = found(t, "blåbÆR");
        let places: Vec<(usize, &str)> = r.hits.iter().map(|h| (h.line, &t[h.pos..h.pos + h.len])).collect();
        assert_eq!(places, [(0, "Blåbær"), (2, "BLÅBÆR"), (2, "blåbær")]);
        assert!(r.hits.iter().all(|h| t[..h.pos].rfind('\n').map_or(0, |i| i + 1) + h.col == h.pos));
        assert_eq!((r.count, r.name_hit), (3, false));

        let many = "a b ".repeat(40);
        let r = found(&many, "A");
        assert_eq!((r.hits.len(), r.count), (HITS, 40), "the first matches, and the number of all");
        assert_eq!(found("ingenting", "NOTAT").count, 0, "a match in the name only");
        let one = BTreeMap::from([("A.md".to_string(), "to\nlinjer".to_string())]);
        for q in ["", "o\nl", "tre"] {
            assert!(search(&one, q).is_empty(), "{q:?}");
        }
        assert!(search(&BTreeMap::from([("A.md".to_string(), format!("{} hemmelig", crate::lock::MAGIC))]), "hemmelig").is_empty(), "a locked note");
    }

    /// Some letters have another length in lower case. The places after them must still be right.
    #[test]
    fn a_search_finds_the_place_after_a_letter_that_changes_length() {
        // The Kelvin sign, the Ångström sign, İ, ẞ and Ⱥ all change length. ẞ gets shorter and Ⱥ
        // gets longer, so a line with both has the same length in lower case.
        let letters = ["a", "å", "Å", "k", "\u{212A}", "\u{212B}", "İ", "ẞ", "ß", "Ⱥ", "i", "🙂", " ", "\n"];
        let mut n: usize = 3;
        for _ in 0..300 {
            let t: String = (0..24)
                .map(|_| {
                    n = (n * 1_103_515_245 + 12_345) % (1 << 31);
                    letters[(n >> 8) % letters.len()]
                })
                .collect();
            for q in ["å", "\u{212B}", "k", "ß", "ẞ", "i", "Ⱥ", "aå"] {
                let Some(r) = search(&BTreeMap::from([("N.md".to_string(), t.clone())]), q).pop() else { continue };
                for h in &r.hits {
                    let hit = &t[h.pos..h.pos + h.len];
                    assert!(hit.to_lowercase().contains(&q.to_lowercase()), "{q:?} gives {hit:?} in {t:?}");
                    assert_eq!(h.line, t[..h.pos].matches('\n').count());
                }
                assert_eq!(r.count, t.to_lowercase().matches(&q.to_lowercase()).count());
            }
        }
    }

    #[test]
    fn tokens_follow_the_prototype_order() {
        let s = "See [[Ideas]] and **bold** with *em* and #tag, `code` ~~x~~ [a](b)";
        let t: Vec<Tok> = inline_tokens(s).into_iter().map(|x| x.kind).collect();
        assert_eq!(t, vec![Tok::Wiki, Tok::Bold, Tok::Italic, Tok::Tag, Tok::Code, Tok::Strike, Tok::Link]);
        assert!(inline_tokens("a#b").is_empty());
        assert!(inline_tokens("snake_case_name").is_empty());
    }

    #[test]
    fn list_lines_parse_tasks_and_numbers() {
        let l = list_line("  - [x] done").unwrap();
        assert!(l.done && l.task.is_some());
        assert_eq!(list_line("12. twelve").unwrap().number, Some((12, '.')));
        assert!(list_line("-nope").is_none());
    }

    /// Applies the changes from `renumber`, for the tests.
    fn renumbered(text: &str, at: usize) -> String {
        let mut t = text.to_string();
        for (r, n) in renumber(text, at).into_iter().rev() {
            t.replace_range(r, &n);
        }
        t
    }

    #[test]
    fn lists_number_again() {
        // The numbers from the report: one list, numbered from its first item.
        assert_eq!(renumbered("1. a\n2. b\n3. c\n2. d\n2. e\n3. f", 4), "1. a\n2. b\n3. c\n4. d\n5. e\n6. f");
        // A new item in the middle moves the items under it down.
        assert_eq!(renumbered("1. a\n2. new\n2. b\n3. c", 1), "1. a\n2. new\n3. b\n4. c");
        // The first number stays, and `)` stays.
        assert_eq!(renumbered("5) a\n5) b", 1), "5) a\n6) b");
        // Nested items, text under an item and blank lines between items stay in the list.
        let t = "1. a\n   1. inner\n   1. inner\n   more\n\n1. b\nlazy\n1. c";
        assert_eq!(renumbered(t, 0), "1. a\n   1. inner\n   1. inner\n   more\n\n2. b\nlazy\n3. c");
        assert_eq!(renumbered(t, 1), "1. a\n   1. inner\n   2. inner\n   more\n\n1. b\nlazy\n1. c");
        // A paragraph, a heading or a bullet list ends the list.
        assert_eq!(renumbered("1. a\n\nText\n\n1. b", 4), "1. a\n\nText\n\n1. b");
        assert_eq!(renumbered("1. a\n# H\n1. b", 2), "1. a\n# H\n1. b");
        assert_eq!(renumbered("1. a\n- x\n1. b", 2), "1. a\n- x\n1. b");
        assert_eq!(renumbered("Intro\n\n3. a\n3. b", 3), "Intro\n\n3. a\n4. b");
        // A line that is no numbered item changes nothing.
        assert!(renumber("- a\n- b", 0).is_empty());
        assert!(renumber("text", 5).is_empty());
    }

    #[test]
    fn preview_counts_on() {
        let markers = |t: &str| match &blocks(t)[..] {
            [Block::List { items, .. }] => items.iter().map(|i| i.marker.clone()).collect::<Vec<_>>(),
            b => panic!("{b:?}"),
        };
        assert_eq!(markers("1. a\n2. b\n3. c\n2. d\n2. e\n3. f"), ["1.", "2.", "3.", "4.", "5.", "6."]);
        assert_eq!(markers("3) a\n1) b"), ["3)", "4)"]);
        assert_eq!(markers("3. a\n1) b"), ["3.", "1)"]);
        assert_eq!(markers("1. a\n  1. x\n  1. y\n1. b\n  1. z"), ["1.", "1.", "2.", "2.", "1."]);
        assert_eq!(markers("1. a\n- b\n1. c"), ["1.", "-", "1."]);
    }

    #[test]
    fn words_and_paragraphs() {
        assert_eq!(words("Hello world, it's 2026.\n```\nskip me\n```\nend"), 5);
        assert_eq!(para_range("a\nb\n\nc", 0), (0, 1));
    }

    /// A click on a link and the way it is drawn follow one rule, and so do the backlinks and a
    /// new name of the note.
    #[test]
    fn a_link_finds_its_note_by_each_spelling() {
        let links = "[[Plan.md]] [[What: now|x]] [[Turer/Hva nå?]] [[Hva nå?]] [[./plan]] [[/Plan\\|p]] [[/Hva nå?]]";
        let old: BTreeMap<String, String> =
            [("Plan.md", ""), ("What- now.md", ""), ("Turer/Hva nå_.md", ""), ("Links.md", links)].map(|(p, t)| (p.to_string(), t.to_string())).into();
        let names = Names::build(&old);
        for (link, note) in [(" plan ", "Plan.md"), ("Plan.md", "Plan.md"), ("What: now", "What- now.md"), ("Hva nå?", "Turer/Hva nå_.md"), ("turer/hva nå?", "Turer/Hva nå_.md"), ("/Plan", "Plan.md"), ("/turer/hva nå?", "Turer/Hva nå_.md")] {
            assert_eq!(names.resolve(link), Some(note), "{link}");
        }
        // A `/` at the start means the notes folder, and `Hva nå_` is not there.
        for link in ["Work/Hva nå?", "Hva", "", "/", "/Hva nå?"] {
            assert_eq!(names.resolve(link), None, "{link}");
        }
        for (note, n) in [("Plan.md", 3), ("What- now.md", 1), ("Turer/Hva nå_.md", 2)] {
            assert_eq!(backlinks(&old, note), [("Links.md".to_string(), n)], "{note}");
        }
        let mut new = old.clone();
        let text = new.remove("Plan.md").unwrap();
        new.insert("Goals.md".into(), text);
        let out = relink(&new, &names, &Names::build(&new), "Plan.md", "Goals.md");
        assert_eq!(out, [("Links.md".to_string(), "[[Goals]] [[What: now|x]] [[Turer/Hva nå?]] [[Hva nå?]] [[Goals]] [[Goals\\|p]] [[/Hva nå?]]".to_string())]);
    }

    #[test]
    fn links_rewrite_with_alias() {
        let files = |name: &str| BTreeMap::from([(format!("{name}.md"), String::new()), ("A.md".into(), "x [[Old|o]] [[old]] [[Other]]".into())]);
        let (old, new) = (files("Old"), files("New"));
        let out = relink(&new, &Names::build(&old), &Names::build(&new), "Old.md", "New.md");
        assert_eq!(out, [("A.md".to_string(), "x [[New|o]] [[New]] [[Other]]".to_string())]);
    }

    #[test]
    fn fuzzy_prefers_substrings() {
        let (a, idx) = fuzzy("slo", "On slow software").unwrap();
        assert_eq!(idx, vec![3, 4, 5]);
        let (b, _) = fuzzy("oss", "On slow software").unwrap();
        assert!(a > b);
        assert!(fuzzy("zz", "abc").is_none());
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;

    #[test]
    fn image_lines_parse() {
        let one = image_line("![A cat](attachments/My%20cat.png)").unwrap();
        assert_eq!(one, vec![Img { alt: "A cat".into(), src: "attachments/My cat.png".into(), embed: false }]);
        let two = image_line("  ![](a.png \"Title\")  ![[Photos/b.jpg|300]]").unwrap();
        assert_eq!(two[0].src, "a.png");
        assert_eq!(two[1], Img { alt: "b".into(), src: "Photos/b.jpg".into(), embed: true });
        assert_eq!(image_line("![x](<with space.png>)").unwrap()[0].src, "with space.png");
        assert_eq!(image_line("![x](https://example.com/a%20b.png)").unwrap()[0].src, "https://example.com/a%20b.png");
        assert!(image_line("text ![x](a.png)").is_none());
        assert!(image_line("![x](a.png) and text").is_none());
        assert!(image_line("![[Note]]").is_none(), "an embed of a note is not an image");
        assert_eq!(percent_decode("%E2%9C%93 100%"), "✓ 100%");
        assert_eq!(percent_decode("%é"), "%é");
    }

    #[test]
    fn image_blocks_and_paths() {
        let b = blocks("Text\n![a](a.png)\nmore");
        assert!(matches!(&b[..], [Block::Para { .. }, Block::Image { .. }, Block::Para { .. }]), "{b:?}");
        assert_eq!(relative("Drafts/Old", "attachments/a.png"), "../../attachments/a.png");
        assert_eq!(relative("", "attachments/a.png"), "attachments/a.png");
        assert_eq!(resolve("Drafts", "../attachments/a.png").as_deref(), Some("attachments/a.png"));
        assert_eq!(resolve("", "../a.png"), None);
        assert_eq!(link_path("My cat (1).png"), "My%20cat%20%281%29.png");
        assert!(is_image("x/Y.JPG") && !is_image("x.md"));
    }

    #[test]
    fn line_breaks_stay() {
        let b = blocks("one\ntwo  \nthree\\\nfour\\\n\n- a\n  more a\nlazy a\n- b\n\n> q1\n> q2");
        match &b[..] {
            [Block::Para { text: p, .. }, Block::List { items, .. }, Block::Quote { text: q, .. }] => {
                assert_eq!(p, "one\ntwo\nthree\nfour\\");
                assert_eq!(items.len(), 2);
                assert_eq!(items[0].text, "a\nmore a\nlazy a");
                assert_eq!((items[0].line, items[1].line), (5, 8));
                assert_eq!(items[1].text, "b");
                assert_eq!(q, "q1\nq2");
            }
            other => panic!("{other:?}"),
        }
        // A heading, a quote or a new item ends a list item.
        let b = blocks("- a\n# H\n- b\n> q");
        assert!(matches!(&b[..], [Block::List { .. }, Block::Heading { .. }, Block::List { .. }, Block::Quote { .. }]), "{b:?}");
    }
}

#[cfg(test)]
mod table_tests {
    use super::*;

    fn table(t: &str) -> (Vec<Align>, Vec<String>, Vec<Vec<String>>) {
        match blocks(t).into_iter().find(|b| matches!(b, Block::Table { .. })) {
            Some(Block::Table { align, head, rows, .. }) => (align, head, rows),
            _ => panic!("no table in {t:?}: {:?}", blocks(t)),
        }
    }

    #[test]
    fn tables_parse() {
        let (align, head, rows) = table("| Name | Qty | Note |\n| :--- | ---: | :-: |\n| **Tea** | 2 | a \\| b |\n| Cake |");
        assert_eq!(align, [Align::Left, Align::Right, Align::Center]);
        assert_eq!(head, ["Name", "Qty", "Note"]);
        // `\|` is a pipe in the text, and a short row gets empty cells.
        assert_eq!(rows, [vec!["**Tea**", "2", "a | b"], vec!["Cake", "", ""]]);
        // The pipes at the ends are optional, and a row with more cells loses the extra ones.
        let (_, head, rows) = table("a | b\n--- | ---\n1 | 2 | 3");
        assert_eq!((head, rows), (vec!["a".to_string(), "b".into()], vec![vec!["1".to_string(), "2".into()]]));
        // One column needs the pipes.
        assert_eq!(table("| One |\n| --- |\n| 1 |").2, [vec!["1"]]);
        // A table without rows is a header.
        assert!(table("| a |\n|---|").2.is_empty());
    }

    #[test]
    fn tables_end_and_interrupt() {
        // A blank line or a new block ends the table. A paragraph above it stays a paragraph.
        let b = blocks("Intro\n| a | b |\n|---|---|\n| 1 | 2 |\n\nAfter\n| x |\n|---|\n- item");
        assert!(
            matches!(&b[..], [Block::Para { .. }, Block::Table { line: 1, .. }, Block::Para { line: 5, .. }, Block::Table { line: 6, .. }, Block::List { .. }]),
            "{b:?}"
        );
        // The delimiter row needs as many cells as the header.
        assert!(matches!(&blocks("| a | b |\n| --- |")[..], [Block::Para { .. }]));
        // Without a pipe a line of dashes is a rule.
        assert!(matches!(&blocks("a\n---")[..], [Block::Para { .. }, Block::Rule]));
        // A table in code stays code.
        assert!(matches!(&blocks("```\n| a |\n|---|\n```")[..], [Block::Pre { .. }]));
        // A list item ends where a table starts.
        let b = blocks("- item\n| a |\n| - |");
        assert!(matches!(&b[..], [Block::List { .. }, Block::Table { .. }]), "{b:?}");
    }

    #[test]
    fn table_lines_match_blocks() {
        use Line::*;
        let t = "Text\n| a | b |\n| - | - |\n| 1 | 2 |\n\n```\n| x |\n|---|\n```\n| c |\n|:-:|";
        let lines: Vec<&str> = t.split('\n').collect();
        assert_eq!(line_kinds(&lines), [Text, TableHead, TableDelim, TableRow, Blank, Fence, Code, Code, Fence, TableHead, TableDelim]);
        assert_eq!(table_cells("| a | `b` |  |"), [2..3, 6..9, 13..13]);
        assert_eq!(table_pipes("| a \\| b |"), [0, 9]);
        assert_eq!(table_delim("|:--|--:|:-:|---|"), Some(vec![Align::Left, Align::Right, Align::Center, Align::Left]));
        assert_eq!(table_delim("| -x- |"), None);
        assert_eq!(table_delim("---"), None);
    }
}
