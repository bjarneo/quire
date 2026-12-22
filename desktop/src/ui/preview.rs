//! The preview: a note drawn as a page, as the design's `renderPreview` draws it.

use rune::{Color, El, Family, Link, Span, TextStyle, Tx, col, el, icon, rich, row, text};

use super::V;
use super::widgets::{CHECK, label};
use crate::app::App;
use crate::md::{self, Block, Tok, Token};
use crate::theme::{self, Pal};

struct Look {
    serif: bool,
    size: f32,
    lh: f32,
    family: Family,
    mono: Family,
    /// The mono font's advance, in em.
    mono_w: f32,
    asc: f32,
    desc: f32,
}

impl Look {
    fn body(&self) -> TextStyle {
        TextStyle::new(self.size, 400.0).family(self.family).lh(self.size * self.lh)
    }
    /// Baseline below the top of a line box of this body text.
    fn baseline(&self, size: f32, lh: f32, asc: f32, desc: f32) -> f32 {
        (lh - (asc + desc) * size) / 2.0 + asc * size
    }
}

/// Rich text for one block: its string, spans, struck ranges and links.
#[derive(Default)]
struct Rich {
    text: String,
    spans: Vec<Span>,
    strikes: Vec<(usize, usize, Option<Color>)>,
    links: Vec<(std::ops::Range<usize>, String)>,
    /// The space of the source that does not break (see `md::pretty`).
    join: Option<usize>,
}

#[derive(Clone, Copy, Default)]
struct Ctx {
    bold: bool,
    italic: bool,
    color: Option<Color>,
}

impl Rich {
    fn push(&mut self, s: &str, cx: Ctx) {
        let a = self.text.len();
        self.text.push_str(s);
        let b = self.text.len();
        if a < b && (cx.bold || cx.italic || cx.color.is_some()) {
            self.spans.push(Span { weight: cx.bold.then_some(600.0), italic: cx.italic, color: cx.color, ..Span::new(a, b) });
        }
    }

    /// The bytes `r` of the source as they are.
    fn plain(&mut self, s: &str, r: std::ops::Range<usize>, cx: Ctx) {
        match self.join.filter(|i| r.contains(i)) {
            Some(i) => self.push(&format!("{}\u{a0}{}", &s[r.start..i], &s[i + 1..r.end]), cx),
            None => self.push(&s[r], cx),
        }
    }

    /// Makes the text from `a` a link, with a line under it.
    fn link(&mut self, a: usize, line: Color, id: String) {
        let b = self.text.len();
        self.spans.push(Span { underline: Some(line), ..Span::new(a, b) });
        self.links.push((a..b, id));
    }

    /// The design's `inl()`: inline Markdown to styled runs.
    fn inline(&mut self, s: &str, cx: Ctx, p: &Pal, look: &Look, names: &md::Names) {
        self.tokens(s, 0..s.len(), &md::inline_tokens(s), cx, p, look, names);
    }

    /// The bytes `r` of the source, which hold these tokens.
    fn tokens(&mut self, s: &str, r: std::ops::Range<usize>, mut tokens: &[Token], cx: Ctx, p: &Pal, look: &Look, names: &md::Names) {
        let mut last = r.start;
        while let Some(t) = tokens.first() {
            self.plain(s, last..t.range.start, cx);
            last = t.range.end;
            let own;
            (own, tokens) = tokens[1..].split_at(md::inside(tokens));
            let inner = t.inner.clone();
            let a = self.text.len();
            match t.kind {
                Tok::Escape => self.plain(s, inner, cx),
                Tok::Code => {
                    // `padding: .12em .38em` at .8em: the background grows by the vertical
                    // padding, and spaces sized to the rest of the horizontal padding take room.
                    let size = look.size * 0.8;
                    self.chip(&s[inner].replace('\n', " "), size, look.mono_w, 0.12 * size, 0.38 * size, cx.color, p.code);
                }
                Tok::Wiki => {
                    let ok = names.resolve(&t.url).is_some();
                    self.plain(s, inner, Ctx { color: Some(if ok { p.acc } else { p.mute }), ..cx });
                    self.link(a, if ok { p.link_line } else { p.mark }, format!("wiki:{}", t.url));
                }
                Tok::Bold => self.tokens(s, inner, own, Ctx { bold: true, ..cx }, p, look, names),
                Tok::Italic => self.tokens(s, inner, own, Ctx { italic: true, ..cx }, p, look, names),
                Tok::Strike => {
                    self.tokens(s, inner, own, Ctx { color: Some(p.mute), ..cx }, p, look, names);
                    self.strikes.push((a, self.text.len(), Some(p.mute)));
                }
                // An image inside a sentence shows its alt text. Lines of images are blocks.
                Tok::Image => {
                    let cx = Ctx { italic: true, color: cx.color.or(Some(p.mute)), ..cx };
                    if inner.is_empty() { self.push("image", cx) } else { self.tokens(s, inner, own, cx, p, look, names) }
                }
                Tok::Link => {
                    self.tokens(s, inner, own, Ctx { color: Some(p.acc), ..cx }, p, look, names);
                    self.link(a, p.acc, format!("url:{}", t.url));
                }
                Tok::Tag => {
                    let size = look.size * 0.72;
                    self.chip(&s[inner], size, look.mono_w, 0.18 * size, 0.45 * size, Some(p.acc), p.soft);
                    self.links.push((a..self.text.len(), format!("tag:{}", t.url)));
                }
            }
        }
        self.plain(s, last..r.end, cx);
    }

    /// A run with a padded background, as CSS draws inline code and tags.
    fn chip(&mut self, t: &str, size: f32, mono_w: f32, pad_y: f32, pad_x: f32, color: Option<Color>, bg: Color) {
        // The background grows by `pad_y` past its text on every side. So the horizontal padding
        // is two spaces: the inner one has the background, and the outer one is the room that the
        // background grows into. A mono space is `mono_w` em wide, which gives its size. No line
        // breaks at a no-break space, so the padding stays with its text.
        let (inner, outer) = ((pad_x - pad_y).max(0.0) / mono_w, pad_y / mono_w);
        self.space(outer, None, 0.0);
        self.space(inner, Some(bg), pad_y);
        let a = self.text.len();
        self.text.push_str(t);
        self.spans.push(Span { mono: true, size: Some(size), color, bg: Some(bg), bg_pad: pad_y, ..Span::new(a, self.text.len()) });
        self.space(inner, Some(bg), pad_y);
        self.space(outer, None, 0.0);
    }

    /// A no-break mono space of this font size.
    fn space(&mut self, size: f32, bg: Option<Color>, bg_pad: f32) {
        let a = self.text.len();
        self.text.push('\u{a0}');
        self.spans.push(Span { mono: true, size: Some(size.max(0.5)), bg, bg_pad, ..Span::new(a, self.text.len()) });
    }

    fn el(self, style: TextStyle, color: Color) -> El {
        let mut e = rich(if self.text.is_empty() { " ".to_string() } else { self.text }, self.spans).font(style).color(color).wrap().span_radius(4.0);
        for (a, b, c) in self.strikes {
            e = e.strike(a, b, c);
        }
        for (r, id) in self.links {
            e = e.link(Link::new(r, id));
        }
        e.on_link(on_link)
    }
}

fn on_link(s: &mut App, id: &str, tx: &mut Tx) {
    if let Some(t) = id.strip_prefix("wiki:") {
        s.open_link(t, tx);
    } else if let Some(t) = id.strip_prefix("tag:") {
        s.search_tag(t);
    } else if let Some(u) = id.strip_prefix("url:") {
        if let Err(e) = tx.open_url(u) {
            s.notice = Some(format!("Could not open {u}: {e}"));
        }
    }
}

pub fn preview(v: V) -> El {
    let s = v.s;
    let set = s.settings();
    let serif = set.preview_font == "serif";
    let size = set.size as f32 + if serif { 3.0 } else { 1.0 };
    let look = Look {
        serif,
        size,
        lh: if serif { 1.62 } else { 1.65 },
        family: if serif { theme::SERIF } else { theme::SANS },
        mono: theme::editor_font(&set.font).family,
        mono_w: 0.6,
        asc: if serif { 0.735 } else { 0.97 },
        desc: if serif { 0.265 } else { 0.25 },
    };
    let blocks = md::blocks(s.active_text());
    // The space above each block. CSS collapses the margins of two blocks into the larger one.
    // The first margin is what is left after the breadcrumb's 30 px bottom margin.
    let mut above: f32 = if v.focus() { 0.0 } else { 30.0 };
    let mut gaps = Vec::with_capacity(blocks.len());
    for (i, b) in blocks.iter().enumerate() {
        let (mt, mb) = margins(&look, b);
        gaps.push(if i == 0 { (mt - above).max(0.0) } else { mt.max(above) });
        above = mb;
    }
    // The address of the palette stands for its colours, because a palette never changes.
    let same = (std::ptr::from_ref(v.p) as usize, serif, set.size, &set.font, s.names_gen);
    let mut out = col().key("preview").w_full();
    let mut from = 0;
    // An image can load or change at any time, so each frame builds it.
    let image = |b: &Block| matches!(b, Block::Image { .. });
    for (n, part) in blocks.chunk_by(|a, b| !image(a) && !image(b)).flat_map(|c| c.chunks(PART)).enumerate() {
        let gaps = &gaps[from..from + part.len()];
        from += part.len();
        let build = || col().w_full().children(part.iter().zip(gaps).map(|(b, gap)| block(v, &look, &s.names, b.clone()).mt(*gap)));
        // The blocks and the look give all gaps but the first.
        out = out.child(if image(&part[0]) { build() } else { rune::memo(format!("pv-part-{n}"), (part, gaps[0].to_bits(), &same), build) });
    }
    out
}

/// Blocks in one cached part of the preview, at most.
const PART: usize = 32;

/// The CSS top and bottom margins of a block.
fn margins(look: &Look, b: &Block) -> (f32, f32) {
    let em = look.size;
    match b {
        Block::Image { .. } => (em * 0.4, em * 0.95),
        Block::Pre { .. } | Block::Table { .. } => (em * 1.2, em * 1.3),
        Block::Heading { level, .. } => {
            let size = em * heading_size(*level);
            match level {
                1 => (0.0, size * 0.7),
                2 => (size * 1.7, size * 0.55),
                _ => (size * 1.5, size * 0.45),
            }
        }
        Block::Rule => (em * 2.2, em * 2.2),
        Block::Quote { .. } => (em * 1.3, em * 1.3),
        Block::List { .. } => (em * 0.25, em),
        Block::Para { .. } => (0.0, em * 0.95),
    }
}

/// The font size of a heading, in em.
fn heading_size(level: usize) -> f32 {
    match level {
        1 => 1.72,
        2 => 1.3,
        _ => 1.08,
    }
}

/// One block, without its margins.
fn block(v: V, look: &Look, names: &md::Names, b: Block) -> El {
    #[cfg(test)]
    crate::speed_tests::ran("preview_block");
    let p = v.p;
    let em = look.size;
    let body = look.body();
    match b {
        Block::Image { line, images } => {
            let mut c = col().key(format!("pv-{line}")).w_full().gap(em * 0.6);
            for (i, img) in images.iter().enumerate() {
                c = c.child(picture(v, img, look).key(format!("img-{i}")));
            }
            c
        }
        Block::Pre { line, text: t } => {
            let style = TextStyle::new((em * 0.74).round(), 400.0).family(look.mono).lh((em * 0.74).round() * 1.65);
            el()
                .key(format!("pv-{line}"))
                .w_full()
                .radius(8.0)
                .fill(p.code)
                .scroll_x()
                .child(el().py(14.0).px(18.0).child(text(if t.is_empty() { " ".into() } else { t }).font(style).color(p.ink2)))
        }
        Block::Heading { line, level, index, text: t } => {
            let (lh, w, track) = match level {
                1 => (1.15, if look.serif { 500.0 } else { 600.0 }, -0.012),
                2 => (1.25, 600.0, 0.0),
                _ => (1.3, 600.0, 0.0),
            };
            let size = em * heading_size(level);
            let style = TextStyle::new(size, w).family(look.family).lh(size * lh).tracking(size * track);
            let mut r = Rich::default();
            r.inline(&t, Ctx::default(), p, look, names);
            let _ = index;
            r.el(style, p.ink).key(format!("pv-{line}")).w_full().role("heading").level(level as u32).label(md::plain(&t))
        }
        Block::Rule => el().h(1.0).w_full().fill(p.line),
        Block::Quote { line, text: t } => {
            let mut r = Rich { join: md::last_space(&t), ..Rich::default() };
            r.inline(&t, Ctx { italic: true, ..Ctx::default() }, p, look, names);
            el()
                .key(format!("pv-{line}"))
                .w_full()
                .pt(em * 0.1)
                .pb(em * 0.1)
                .pl(em * 1.1 + 2.0)
                .border_sides([0.0, 0.0, 0.0, 2.0], p.mark)
                .child(r.el(body.italic(), p.ink2).w_full())
        }
        Block::List { line, items } => {
            let mut c = col().key(format!("pv-{line}")).w_full().role("list");
            let gap = em * 0.25;
            let text_base = look.baseline(em, em * look.lh, look.asc, look.desc);
            // The markers of a level share one column, as wide as its longest number, so the
            // texts line up. A bullet and a task box use the same column.
            let ns = em * 0.78;
            let mut columns = std::collections::BTreeMap::<usize, f32>::new();
            for it in &items {
                let numbered = !it.task && it.marker.starts_with(|c: char| c.is_ascii_digit());
                let w = if numbered { it.marker.len() as f32 * look.mono_w * ns } else { 0.0 };
                let column = columns.entry(it.level).or_insert(em);
                *column = column.max(w);
            }
            for (i, it) in items.into_iter().enumerate() {
                let column = columns[&it.level];
                let mut r = Rich { join: md::last_space(&it.text), ..Rich::default() };
                r.inline(&it.text, Ctx { color: it.done.then_some(p.mute), ..Ctx::default() }, p, look, names);
                let n = r.text.len();
                let mut te = r.el(body, p.ink).grow(1.0).shrink().min_w(0.0);
                if it.done {
                    te = te.strike(0, n, Some(p.mark));
                }
                let marker = if it.task {
                    let sz = em * 0.85;
                    let top = text_base - sz + em * 0.1;
                    let line_no = it.line;
                    let mut bx = row()
                        .key("box")
                        .size(sz, sz)
                        .mt(top)
                        .mr(column - sz)
                        .center()
                        .radius(3.0)
                        .border(1.5, if it.done { p.button } else { p.mark })
                        .role("checkbox")
                        .checked(it.done)
                        .cursor(rune::Cursor::Pointer)
                        .on_press(move |s: &mut App| s.toggle_task(line_no));
                    if it.done {
                        // `on_acc` reads on the solid accent. The accent for text can be lighter.
                        bx = bx.fill(p.button).child(icon(&CHECK, 9.0).color(p.on_acc));
                    }
                    bx
                } else if it.marker.as_bytes()[0].is_ascii_digit() {
                    let nlh = ns * look.lh;
                    let shift = text_base - look.baseline(ns, nlh, 1.025, 0.275);
                    row().key("num").w(column).justify_end().mt(shift).child(text(it.marker.clone()).font(TextStyle::new(ns, 400.0).family(look.mono).lh(nlh)).color(p.mute))
                } else {
                    row().key("bullet").w(column).justify_center().child(text("•").font(body).color(p.acc))
                };
                let li = row()
                    .key(format!("li-{}", it.line))
                    .w_full()
                    .gap(em * 0.65)
                    .ml(it.level as f32 * 1.5 * em)
                    .mt(if i == 0 { 0.0 } else { gap })
                    .child(marker)
                    .child(te);
                c = c.child(li);
            }
            c
        }
        Block::Table { line, align, head, rows } => table(v, look, names, line, &align, &head, &rows),
        Block::Para { line, text: t } if is_tag_line(&t) => tag_line(v, look, line, &t),
        Block::Para { line, text: t } => {
            let mut r = Rich { join: md::last_space(&t), ..Rich::default() };
            r.inline(&t, Ctx::default(), p, look, names);
            r.el(body, p.ink).key(format!("pv-{line}")).w_full()
        }
    }
}

/// The widths of a table's columns: the widest content of each one when all of it fits.
/// Otherwise the widest columns give up room first, so a short value, such as a date, stays on
/// one line. A column is never narrower than its longest word.
fn column_widths(natural: &[f32], fit: &[f32], avail: f32) -> Vec<f32> {
    let at = |cap: f32| -> Vec<f32> { natural.iter().zip(fit).map(|(n, f)| n.min(cap).max(*f)).collect() };
    let fits = |cap: f32| at(cap).iter().sum::<f32>() <= avail;
    let (mut low, mut high) = (0.0, natural.iter().copied().fold(0.0, f32::max));
    if fits(high) {
        return at(high);
    }
    for _ in 0..24 {
        let cap = (low + high) / 2.0;
        if fits(cap) { low = cap } else { high = cap }
    }
    at(low)
}

/// A table: a rule under the header and between the rows, and no lines between the columns.
/// A table whose words are wider than the text scrolls sideways.
fn table(v: V, look: &Look, names: &md::Names, line: usize, align: &[md::Align], head: &[String], rows: &[Vec<String>]) -> El {
    let p = v.p;
    let em = look.size;
    let size = em * 0.9;
    let body = TextStyle::new(size, 400.0).family(look.family).lh(size * 1.5).features("'tnum' 1");
    let bold = TextStyle { weight: 600.0, ..body };
    let n = align.len();
    let (pad_x, pad_y) = (em * 0.75, em * 0.45);
    // The first and last columns line up with the text above and below the table.
    let pl = |j: usize| if j == 0 { 0.0 } else { pad_x };
    let pr = |j: usize| if j + 1 == n { 0.0 } else { pad_x };
    let cell = |t: &str| {
        let mut r = Rich::default();
        r.inline(t, Ctx::default(), p, look, names);
        r
    };
    let head: Vec<Rich> = head.iter().map(|t| cell(t)).collect();
    let rows: Vec<Vec<Rich>> = rows.iter().map(|r| r.iter().map(|t| cell(t)).collect()).collect();
    // Each column's widest content on one line, and its longest word. A point more keeps a
    // cell at its widest from wrapping its last word.
    let mut natural: Vec<f32> = (0..n).map(|j| pl(j) + pr(j)).collect();
    let mut fit = natural.clone();
    for (cells, style) in std::iter::once((&head, bold)).chain(rows.iter().map(|r| (r, body))) {
        for (j, r) in cells.iter().enumerate().filter(|(_, r)| !r.text.is_empty()) {
            let (min, max) = rune::text::content_widths(&r.text, &r.spans, style);
            natural[j] = natural[j].max(max + 1.0 + pl(j) + pr(j));
            fit[j] = fit[j].max(min + 1.0 + pl(j) + pr(j));
        }
    }
    // The text width from the last layout. Before the first layout, the readable width.
    let key = format!("pv-{line}");
    let avail = rune::memo::layout_with(&key, |r| r[2].floor()).unwrap_or(em * 0.6 * 72.0);
    let widths = column_widths(&natural, &fit, avail);
    let row_el = |key: String, cells: Vec<Rich>, style: TextStyle, color: Color, role: &'static str| {
        let mut r = row().key(key).role("row");
        for (j, c) in cells.into_iter().enumerate() {
            let a = match align[j] {
                md::Align::Left => rune::Align::Start,
                md::Align::Center => rune::Align::Center,
                md::Align::Right => rune::Align::End,
            };
            r = r.child(col().key(format!("c{j}")).w(widths[j]).pl(pl(j)).pr(pr(j)).py(pad_y).role(role).child(c.el(style, color).align(a).w_full()));
        }
        r
    };
    let rule = |key: String, color: Color| el().key(key).h(1.0).w_full().fill(color).a11y_hidden();
    let mut t = col().key("table").role("table").w(widths.iter().sum()).child(row_el("head".into(), head, bold, p.ink, "columnheader")).child(rule("rule-head".into(), p.mark));
    let last = rows.len();
    for (i, cells) in rows.into_iter().enumerate() {
        t = t.child(row_el(format!("r{i}"), cells, body, p.ink, "cell"));
        if i + 1 < last {
            t = t.child(rule(format!("rule-{i}"), p.line));
        }
    }
    // The right edge fades while columns are hidden past it.
    col().key(key).w_full().scroll_x().scroll_edge_fade(32.0).child(t)
}

/// One image at its own size, or narrower to fit the column. A box holds its place while it
/// loads, and a line says so when there is no file.
fn picture(v: V, img: &md::Img, look: &Look) -> El {
    let p = v.p;
    let s = v.s;
    let note = |msg: String| {
        row()
            .w_full()
            .px(14.0)
            .py(10.0)
            .radius(6.0)
            .fill(p.code)
            .child(label(msg, theme::sans(look.size * 0.8, 400.0), p.mute).wrap().grow(1.0).shrink())
    };
    let handle = match s.image_source(img) {
        crate::images::Source::File(path) => s.images.file(&path).map(Ok),
        crate::images::Source::Url(url) => match s.images.remote(&url) {
            crate::images::Remote::Ready(i) => Some(Ok(i)),
            crate::images::Remote::Loading => None,
            crate::images::Remote::Failed(e) => Some(Err(format!("Could not load {url}: {e}"))),
        },
        crate::images::Source::Missing(src) => Some(Err(format!("No image at {src}"))),
    };
    let alt = if img.alt.is_empty() { "Image".to_string() } else { img.alt.clone() };
    match handle {
        Some(Ok(i)) if i.image.error().is_some() => note(format!("Could not show {}. The file is damaged, or Quire cannot draw this type of image.", img.src)),
        Some(Ok(i)) => {
            // A pending image paints when its pixels arrive. Its own width caps the picture.
            let mut pic = el().pixels(i.image.pixels()).w_full().radius(6.0).clip_rounded(6.0).role("img").label(alt.clone()).help(alt);
            if let Some(w) = i.width() {
                pic = pic.max_w(w);
            }
            row().w_full().child(pic)
        }
        Some(Err(msg)) => note(msg),
        _ => el().w_full().h(look.size * 6.0).radius(6.0).fill(p.code).role("img").label(alt),
    }
}

/// A paragraph of nothing but `#tags`.
fn is_tag_line(t: &str) -> bool {
    let words: Vec<&str> = t.split_whitespace().collect();
    !words.is_empty() && words.iter().all(|w| md::inline_tokens(w).first().is_some_and(|t| t.kind == Tok::Tag && t.range == (0..w.len())))
}

/// Tags drawn as chips with CSS's exact padding, on the paragraph's baseline.
fn tag_line(v: V, look: &Look, line: usize, t: &str) -> El {
    let p = v.p;
    let em = look.size;
    let lh = em * look.lh;
    let (a, d) = (theme::px(look.asc * em), theme::px(look.desc * em));
    let base = (lh - a - d) / 2.0 + a;
    let size = em * 0.72;
    let (ma, md_) = theme::metrics(look.mono);
    let (ca, cd) = (theme::px(ma * size), theme::px(md_ * size));
    let pad_y = 0.18 * size;
    let space = em * 0.25;
    let mut r = row().key(format!("pv-{line}")).w_full().h(lh).flex_wrap().gap(space).items_start();
    for (i, w) in t.split_whitespace().enumerate() {
        let tag = w[1..].to_string();
        r = r.child(
            row()
                .key(format!("tag-{i}"))
                .mt(base - ca - pad_y)
                .py(pad_y)
                .px(0.45 * size)
                .radius(4.0)
                .fill(p.soft)
                .cursor(rune::Cursor::Pointer)
                .role("link")
                .label(w.to_string())
                .on_press(move |s: &mut App| s.search_tag(&tag))
                .child(text(w).font(TextStyle::new(size, 400.0).family(look.mono).lh(ca + cd)).color(p.acc)),
        );
    }
    r
}



#[cfg(test)]
mod tests {
    use super::*;

    /// `ColumnWidthsTest` on Android has the same cases.
    #[test]
    fn only_the_long_columns_of_a_table_wrap() {
        let widths = |natural: &[f32], fit: &[f32], avail| column_widths(natural, fit, avail).iter().map(|w| w.round()).collect::<Vec<_>>();
        // All of it fits.
        assert_eq!(widths(&[100.0, 50.0], &[20.0, 20.0], 200.0), [100.0, 50.0]);
        // A name wraps, and the size and the date beside it do not.
        assert_eq!(widths(&[336.0, 113.0, 171.0], &[158.0, 78.0, 138.0], 607.0), [323.0, 113.0, 171.0]);
        // Long columns share the room.
        assert_eq!(widths(&[2000.0, 400.0, 90.0], &[60.0, 60.0, 40.0], 690.0), [300.0, 300.0, 90.0]);
        // A long word takes room from the other columns.
        assert_eq!(widths(&[400.0, 200.0, 200.0], &[350.0, 60.0, 60.0], 600.0), [350.0, 125.0, 125.0]);
        // The words alone are too wide, so the table scrolls.
        assert_eq!(widths(&[400.0, 300.0], &[380.0, 250.0], 600.0), [380.0, 250.0]);
        assert!(widths(&[], &[], 600.0).is_empty());
    }

    /// A line can break before a chip, but not between the padding and the text of the chip.
    #[test]
    fn the_padding_of_a_chip_stays_with_its_text() {
        let mut r = Rich::default();
        r.push("and ", Ctx::default());
        r.chip("code", 15.0, 0.6, 1.8, 5.7, None, Color::BLACK);
        assert_eq!(r.text, "and \u{a0}\u{a0}code\u{a0}\u{a0}");
        // The padding and the text take the room that CSS gives them.
        let room: f32 = r.spans.iter().filter(|s| s.size != Some(15.0)).map(|s| s.size.unwrap() * 0.6).sum();
        assert!((room - 2.0 * 5.7).abs() < 0.01, "{room}");
        // A chip alone is one unbreakable run, so its narrowest width is its whole width.
        let mut chip = Rich::default();
        chip.chip("code", 15.0, 0.6, 1.8, 5.7, None, Color::BLACK);
        let (narrowest, widest) = rune::text::content_widths(&chip.text, &chip.spans, TextStyle::new(19.0, 400.0).family(theme::SERIF));
        assert_eq!(narrowest, widest);
    }
}
