//! Inline Markdown: the marks inside a line, or inside the lines of a paragraph. The rules are
//! CommonMark's, with the design's `[[note links]]` and `#tags` and GitHub's `~~strike~~`.
//! The Android app has the same scanner in `core/InlineMarks.kt`.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::md::{is_image, link_target};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    Code,
    Wiki,
    Bold,
    Italic,
    Strike,
    Link,
    Image,
    Tag,
    /// A backslash and a mark, which shows as the mark.
    Escape,
}

/// One piece of inline Markdown: its bytes with the marks, and the bytes that the preview shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: Tok,
    pub range: Range<usize>,
    pub inner: Range<usize>,
    /// The address of a link, the note of a note link, the file of an image or the name of a tag.
    pub url: String,
}

/// More open marks than this do not go into each other, and a longer run is no mark. Each view
/// draws one token inside another, so a line of nothing but marks must not nest without an end.
const MAX_OPEN: usize = 32;
const MAX_RUN: usize = 9;

/// A run of `*`, `_` or `~~` that can open or close a token. The marks go from the side of the
/// text, so `at` and `len` are what is left, and `run` is the length at first.
struct Run {
    mark: u8,
    at: usize,
    len: usize,
    run: usize,
    open: bool,
    close: bool,
}

/// A `[` or `![` that waits for its `](address)`, and how many runs come before it.
struct Bracket {
    at: usize,
    image: bool,
    runs: usize,
}

/// The inline tokens of a text, in order. The tokens inside a token come right after it.
pub fn inline_tokens(s: &str) -> Vec<Token> {
    let b = s.as_bytes();
    let mut out: Vec<Token> = Vec::new();
    let mut runs: Vec<Run> = Vec::new();
    let mut brackets: Vec<Bracket> = Vec::new();
    // A link holds no other link, so the first `dead` brackets, which hold one, make none.
    let mut dead = 0;
    let mut ticks: Option<BTreeMap<usize, usize>> = None;
    // The next `]` or line break after the last `[[`, so a line of brackets is read once.
    let mut end_of_wiki = 0;
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        let at = i;
        i += 1;
        match c {
            b'\\' if b.get(i).is_some_and(u8::is_ascii_punctuation) => {
                i += 1;
                out.push(Token { kind: Tok::Escape, range: at..i, inner: at + 1..i, url: String::new() });
            }
            b'`' => {
                i = scan(b, i, |x| x == b'`');
                let n = i - at;
                let last = ticks.get_or_insert_with(|| tick_runs(b));
                if last.get(&n).is_some_and(|&l| l >= i) {
                    let (inner, end) = code_end(b, i, n);
                    out.push(Token { kind: Tok::Code, range: at..end, inner, url: String::new() });
                    i = end;
                }
            }
            b'[' | b'!' => {
                let image = c == b'!';
                if image && b.get(i) != Some(&b'[') {
                    continue;
                }
                let open = at + usize::from(image);
                i = open + 1;
                // In `[[[note]]]` the outer brackets are text.
                if b.get(i) == Some(&b'[') && b.get(i + 1) != Some(&b'[') {
                    if end_of_wiki <= i {
                        end_of_wiki = scan(b, i + 1, |x| x != b']' && x != b'\n');
                    }
                    if let Some(t) = wiki(s, open, end_of_wiki) {
                        i = t.range.end;
                        if image && is_image(&t.url) {
                            out.push(embed(s, t));
                        } else {
                            dead = brackets.len();
                            out.push(t);
                        }
                        continue;
                    }
                }
                brackets.push(Bracket { at, image, runs: runs.len() });
            }
            b']' => {
                let Some(o) = brackets.pop() else { continue };
                let live = o.image || brackets.len() >= dead;
                dead = dead.min(brackets.len());
                if !live || b.get(i) != Some(&b'(') {
                    continue;
                }
                let Some((url, end)) = link_dest(s, i + 1) else { continue };
                let inner = o.at + 1 + usize::from(o.image)..at;
                // A link without a text has nothing to press.
                if url.is_empty() || (!o.image && s[inner.clone()].trim().is_empty()) {
                    continue;
                }
                emphasis(runs.drain(o.runs..), &mut out);
                if !o.image {
                    dead = brackets.len();
                }
                let kind = if o.image { Tok::Image } else { Tok::Link };
                out.push(Token { kind, range: o.at..end, inner, url });
                i = end;
            }
            b'*' | b'_' | b'~' => {
                i = scan(b, i, |x| x == c);
                let len = i - at;
                if len > MAX_RUN || (c == b'~' && len != 2) {
                    continue;
                }
                let (open, close) = flanks(c, s[..at].chars().next_back(), s[i..].chars().next());
                runs.push(Run { mark: c, at, len, run: len, open, close });
            }
            b'#' => {
                if let Some(end) = tag_end(s, at) {
                    out.push(Token { kind: Tok::Tag, range: at..end, inner: at..end, url: s[at + 1..end].to_string() });
                    i = end;
                }
            }
            b'h' | b'H' => i = address_end(s, at).unwrap_or(i),
            _ => {}
        }
    }
    emphasis(runs.into_iter(), &mut out);
    out.sort_by(|x, y| x.range.start.cmp(&y.range.start).then(y.range.end.cmp(&x.range.end)));
    // A tag in the text of a link is part of the link.
    let mut link = 0;
    out.retain(|t| {
        if t.range.start < link {
            return t.kind != Tok::Tag;
        }
        if matches!(t.kind, Tok::Link | Tok::Image) {
            link = t.range.end;
        }
        true
    });
    out
}

/// How many of the tokens after the first one are inside it.
pub fn inside(tokens: &[Token]) -> usize {
    let Some((t, rest)) = tokens.split_first() else { return 0 };
    rest.iter().take_while(|x| x.range.start < t.range.end).count()
}

/// The text without its marks, as the preview shows it.
pub fn plain(s: &str) -> String {
    let mut hide: Vec<Range<usize>> = Vec::new();
    let mut out = String::new();
    for t in inline_tokens(s) {
        hide.push(t.range.start..t.inner.start);
        hide.push(t.inner.end..t.range.end);
    }
    hide.sort_by_key(|r| (r.start, r.end));
    let mut at = 0;
    for r in hide {
        if r.start > at {
            out.push_str(&s[at..r.start]);
        }
        at = at.max(r.end);
    }
    out.push_str(&s[at..]);
    out
}

/// The part of `r` without the spaces around it.
pub fn trimmed(s: &str, r: Range<usize>) -> Range<usize> {
    let t = &s[r.clone()];
    let start = r.start + (t.len() - t.trim_start().len());
    start..start + t.trim().len()
}

/// Index of the first byte at or after `from` that is `stop`, scanning while `ok` holds.
pub fn scan(b: &[u8], from: usize, ok: impl Fn(u8) -> bool) -> usize {
    let mut j = from;
    while j < b.len() && ok(b[j]) {
        j += 1;
    }
    j
}

/// A letter or a number of any language, or an accent that follows one: `å` can be `a` and a ring.
pub fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\u{300}'..='\u{36f}')
}

/// Whether a run of marks between two characters can open a token, and whether it can close one.
/// Marks beside a space do not, so `2 * 3 * 4` stays. Marks inside a word do, but for `_`, so
/// `snake_case` stays. CommonMark looks at every punctuation mark here. This looks only at the
/// ones that start or end a phrase, because `**Pris:**100` is bold to its writer.
fn flanks(mark: u8, before: Option<char>, after: Option<char>) -> (bool, bool) {
    let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let word = |c: Option<char>| c.is_some_and(is_letter);
    let ends = after.is_some_and(|c| ")]}>»”’.,:;!?…\"'".contains(c));
    let starts = before.is_some_and(|c| "([{<«“‘„\"'".contains(c));
    let open = !space(after) && !(ends && word(before));
    let close = !space(before) && !(starts && word(after));
    if mark == b'_' { (open && !word(before), close && !word(after)) } else { (open, close) }
}

/// CommonMark's `process emphasis`: each run that can close looks back for the nearest run that
/// opened with the same mark.
fn emphasis(runs: impl Iterator<Item = Run>, out: &mut Vec<Token>) {
    let mut open: Vec<Run> = Vec::new();
    // The runs before this place did not open for this sort of closing run, so none looks twice.
    let mut floor = [0usize; 18];
    for mut r in runs {
        while r.close && r.len > 0 {
            let mark = [b'*', b'_', b'~'].iter().position(|&m| m == r.mark).unwrap_or(0);
            let sort = mark * 6 + usize::from(r.open) * 3 + r.run % 3;
            let Some(k) = (floor[sort]..open.len()).rev().find(|&k| pairs(&open[k], &r)) else {
                floor[sort] = open.len();
                break;
            };
            open.truncate(k + 1);
            floor.iter_mut().for_each(|f| *f = (*f).min(k));
            let o = &mut open[k];
            let n = if o.len > 1 && r.len > 1 { 2 } else { 1 };
            let kind = if r.mark == b'~' { Tok::Strike } else if n == 2 { Tok::Bold } else { Tok::Italic };
            o.len -= n;
            out.push(Token { kind, range: o.at + o.len..r.at + n, inner: o.at + o.len + n..r.at, url: String::new() });
            r.at += n;
            r.len -= n;
            if o.len == 0 {
                open.pop();
            }
        }
        if r.open && r.len > 0 {
            if open.len() == MAX_OPEN {
                open.remove(0);
                floor.iter_mut().for_each(|f| *f = f.saturating_sub(1));
            }
            open.push(r);
        }
    }
}

/// The rule of three keeps `*a**b*` as one token: runs that open and close at the same time do
/// not pair when their lengths add up to a multiple of three.
fn pairs(o: &Run, c: &Run) -> bool {
    o.mark == c.mark && (c.mark == b'~' || !(o.close || c.open) || (o.run + c.run) % 3 != 0 || (o.run % 3 == 0 && c.run % 3 == 0))
}

/// Where the last run of backticks of each length starts.
fn tick_runs(b: &[u8]) -> BTreeMap<usize, usize> {
    let mut last = BTreeMap::new();
    let mut i = scan(b, 0, |x| x != b'`');
    while i < b.len() {
        let end = scan(b, i, |x| x == b'`');
        last.insert(end - i, i);
        i = scan(b, end, |x| x != b'`');
    }
    last
}

/// The code that starts at `i` and the end of its closing run of `n` backticks, which is there.
/// One space at each side goes, so that code can start with a backtick.
fn code_end(b: &[u8], i: usize, n: usize) -> (Range<usize>, usize) {
    let (mut a, mut end) = (i, i);
    while end - a != n {
        a = scan(b, end, |x| x != b'`');
        end = scan(b, a, |x| x == b'`');
    }
    let space = |k: usize| matches!(b[k], b' ' | b'\n');
    let pad = usize::from(space(i) && space(a - 1) && (i..a).any(|k| !space(k)));
    (i + pad..a - pad, end)
}

/// The `[[note]]` or `[[note|other text]]` with its `[[` at `at` and the next `]` at `close`.
fn wiki(s: &str, at: usize, close: usize) -> Option<Token> {
    let text = s[close..].starts_with("]]").then(|| &s[at + 2..close])?;
    let url = link_target(text);
    if url.is_empty() {
        return None;
    }
    let pipe = text.find('|').unwrap_or(text.len());
    let name = text[..pipe].strip_suffix('\\').filter(|_| pipe < text.len()).map_or(pipe, str::len);
    let other = trimmed(s, (at + 2 + pipe + 1).min(close)..close);
    let inner = if other.is_empty() { trimmed(s, at + 2..at + 2 + name) } else { other };
    Some(Token { kind: Tok::Wiki, range: at..close + 2, inner, url })
}

/// `![[Photos/cat.png]]` in a sentence shows as `cat`, as `![cat](Photos/cat.png)` does.
fn embed(s: &str, t: Token) -> Token {
    let from = t.range.start + 2;
    let text = &s[from..t.range.end - 2];
    let name = trimmed(s, from..from + text.find('|').unwrap_or(text.len()));
    let start = name.start + s[name.clone()].rfind('/').map_or(0, |i| i + 1);
    let end = start + s[start..name.end].rfind('.').unwrap_or(name.end - start);
    Token { kind: Tok::Image, range: t.range.start - 1..t.range.end, inner: start..end, url: t.url }
}

/// The address from `i`, which follows `](`, and the place after its `)`. Brackets in an address
/// come in pairs, as in `Rust_(programming_language)`. A `"title"` can follow, and it is left out.
pub fn link_dest(s: &str, i: usize) -> Option<(String, usize)> {
    let b = s.as_bytes();
    let space = |i: usize| s.len() - s[i..].trim_start().len();
    let escaped = |k: usize| b[k] == b'\\' && b.get(k + 1).is_some_and(u8::is_ascii_punctuation);
    let start = space(i);
    let (url, end) = if b.get(start) == Some(&b'<') {
        let mut k = start + 1;
        while !matches!(b.get(k)?, b'<' | b'>' | b'\n') {
            k += if escaped(k) { 2 } else { 1 };
        }
        (b[k] == b'>').then(|| (&s[start + 1..k], k + 1))?
    } else {
        let mut depth = 0;
        let mut k = start;
        while let Some(c) = s[k..].chars().next() {
            match c {
                '(' => depth += 1,
                ')' if depth == 0 => break,
                ')' => depth -= 1,
                c if c.is_whitespace() || c.is_control() => break,
                _ => {}
            }
            // More open brackets than this make no address. CommonMark allows a limit.
            if depth > 32 {
                return None;
            }
            k += if escaped(k) { 2 } else { c.len_utf8() };
        }
        (depth == 0).then(|| (&s[start..k], k))?
    };
    let mut k = space(end);
    if let Some(q) = b.get(k).filter(|q| k > end && matches!(q, b'"' | b'\'' | b'(')) {
        let q = if *q == b'(' { b')' } else { *q };
        k += 1;
        while *b.get(k)? != q {
            if q == b')' && b[k] == b'(' {
                return None;
            }
            k += if escaped(k) { 2 } else { 1 };
        }
        k = space(k + 1);
    }
    (b.get(k) == Some(&b')')).then(|| (unescape(url), k + 1))
}

/// A text without the backslashes before its marks.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        out.push(if c == '\\' { it.next_if(char::is_ascii_punctuation).unwrap_or(c) } else { c });
    }
    out
}

/// The end of a `#tag` at `i`: a letter, then letters, numbers, `_`, `/` and `-`. A `_` before
/// the tag and at its end is a mark, as in `_#tag_`.
fn tag_end(s: &str, i: usize) -> Option<usize> {
    let before = s[..i].trim_end_matches('_').chars().next_back();
    let t = &s[i + 1..];
    if before.is_some_and(|c| is_letter(c) || matches!(c, '#' | '&' | '/')) || !t.starts_with(char::is_alphabetic) {
        return None;
    }
    let len = t.find(|c: char| !is_letter(c) && !matches!(c, '_' | '/' | '-')).unwrap_or(t.len());
    Some(i + 1 + t[..len].trim_end_matches('_').len())
}

/// The end of a web address at `i` in the text. It holds no marks, so `__main__` stays in it.
fn address_end(s: &str, i: usize) -> Option<usize> {
    let t = &s[i..];
    let starts = |h: &str| t.get(..h.len()).is_some_and(|x| x.eq_ignore_ascii_case(h));
    if !(starts("http://") || starts("https://")) || s[..i].chars().next_back().is_some_and(is_letter) {
        return None;
    }
    let len = t.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '[' | ']' | '`' | '"')).unwrap_or(t.len());
    // The marks around an address are not part of it, as in `**https://quire.app**`.
    Some(i + t[..len].trim_end_matches(['?', '!', '.', ',', ':', ';', '*', '_', '~', '\'', '(', ')']).len())
}
