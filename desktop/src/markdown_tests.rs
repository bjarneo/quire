//! Tests of the Markdown rules and the editing helpers with odd text: Norwegian letters, emoji,
//! combining marks and unfinished marks. `core/MdRulesTest.kt` in the Android app has the same
//! cases.

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::app::App;
use crate::format::{Edit, Fmt, apply};
use crate::md::{self, Block, Tok, Token};

const ACTIONS: [Fmt; 11] =
    [Fmt::Bold, Fmt::Italic, Fmt::Strike, Fmt::Code, Fmt::Link, Fmt::Wiki, Fmt::Heading, Fmt::Bullet, Fmt::Number, Fmt::Task, Fmt::Quote];

/// An empty home folder of its own for a test, gone when the test ends.
struct Home(std::path::PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs `f` on the whole app, with `note` as the text of the open note.
fn with_app(name: &str, note: &str, f: impl FnOnce(&mut Runtime<App>)) {
    let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = Home(std::env::temp_dir().join(format!("quire-md-{name}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&home.0);
    // SAFETY: the ENV lock keeps other tests that read these variables out.
    unsafe {
        std::env::set_var("HOME", &home.0);
        std::env::set_var("XDG_CONFIG_HOME", home.0.join("cfg"));
        std::env::set_var("XDG_DATA_HOME", home.0.join("data"));
    }
    let mut rt = Runtime::new(crate::app::init(), crate::ui::view, (1280.0, 800.0), Env { system_dark: false, scale: 1.0 });
    rt.frame(1.0 / 60.0);
    rt.update(|s, _| {
        s.mode = crate::app::Mode::Source;
        let a = s.active.clone().unwrap();
        s.set_text(&a, note.into());
    });
    rt.frame(1.0 / 60.0);
    f(&mut rt);
}

/// The text after an edit, with `|` at the ends of the new selection.
fn applied(t: &str, ed: &Edit) -> String {
    let mut out = format!("{}{}{}", &t[..ed.start], ed.insert, &t[ed.end..]);
    let (x, y) = ed.sel;
    out.insert(y, '|');
    if x != y {
        out.insert(x, '|');
    }
    out
}

/// Runs a toolbar action on `text`, where `|` marks the selection.
fn act(text: &str, f: Fmt) -> String {
    let a = text.find('|').unwrap();
    let t = text.replacen('|', "", 1);
    let b = t.find('|').unwrap_or(a);
    let t = t.replacen('|', "", 1);
    applied(&t, &apply(&t, a, b, f))
}

#[test]
fn marks_go_beside_letters_of_more_than_one_byte() {
    assert_eq!(act("på| ", Fmt::Italic), "på*|* ");
    assert_eq!(act("blå|bær|", Fmt::Code), "blå`|bær|`");
    assert_eq!(act("€|x|€", Fmt::Bold), "€**|x|**€");
    assert_eq!(act("🙂|x|🙂", Fmt::Strike), "🙂~~|x|~~🙂");
    // Every action at every place in text with letters of 2, 3 and 4 bytes.
    let t = "æ ø\n- å€ 🙂\u{200d}👩\u{1f3fd} a\u{30a}";
    let cuts: Vec<usize> = t.char_indices().map(|(i, _)| i).chain([t.len()]).collect();
    for f in ACTIONS {
        for &a in &cuts {
            for &b in &cuts {
                applied(t, &apply(t, a, b, f));
            }
        }
    }
}

#[test]
fn a_name_without_md_stays_whole() {
    // The third byte from the end of these names is inside a letter.
    for name in ["åre", "Blåba", "€x", "🙂", "å", "", "md", "a.m"] {
        assert_eq!(md::strip_md(name), name);
        assert_eq!(md::base(&format!("Mappe/{name}")), name);
    }
    assert_eq!(md::strip_md("Blåbær.MD"), "Blåbær");
    assert_eq!(md::base("Ærfugl/Øre.md"), "Øre");
}

#[test]
fn search_finds_the_letters_of_the_note() {
    let find = |text: &str, q: &str| -> Vec<String> {
        let files = std::collections::BTreeMap::from([("a.md".to_string(), text.to_string())]);
        let hits = md::search(&files, q).into_iter().flat_map(|r| r.hits);
        hits.map(|h| {
            let ln = text.split('\n').nth(h.line).unwrap();
            assert_eq!(ln[h.col..h.col + h.len], text[h.pos..h.pos + h.len]);
            text[h.pos..h.pos + h.len].to_string()
        }).collect()
    };
    assert_eq!(find("Blåbær\nog BLÅBÆR", "blåbær"), ["Blåbær", "BLÅBÆR"]);
    assert_eq!(find("İİİİ x", "x"), ["x"]);
    assert_eq!(find("İstanbul på høsten", "HØST"), ["høst"]);
    assert_eq!(find("aæ İ ẞ æ", "æ"), ["æ", "æ"], "a line with a longer and a shorter lowercase letter");
    assert_eq!(find("STRAẞE", "straße"), ["STRAẞE"]);
    assert_eq!(find("aaaa", "aa"), ["aa", "aa"]);
}

#[test]
fn search_shows_lines_that_change_length_in_lowercase() {
    // "İ" is 2 bytes and its lowercase form is 3.
    with_app("search", "İstanbul på høsten\naæ İ\nÅ Ø", |rt| {
        for q in ["a", "n", "st", "æ", "p", "ø", "å", "høst", "i", "İ", "x"] {
            rt.update(|s, tx| {
                s.open_search(tx);
                s.query = rune::TextEdit::new(q);
            });
            rt.frame(1.0 / 60.0);
        }
    });
}

/// The blocks of a note in short: a letter for each kind, with its text.
fn shape(t: &str) -> Vec<String> {
    md::blocks(t)
        .into_iter()
        .map(|b| match b {
            Block::Pre { text, .. } => format!("code {text}"),
            Block::Heading { level, text, .. } => format!("h{level} {text}"),
            Block::Rule => "rule".into(),
            Block::Quote { text, .. } => format!("quote {text}"),
            Block::List { items, .. } => {
                let it: Vec<String> = items.iter().map(|i| format!("{}{} {}", "  ".repeat(i.level), i.marker, i.text)).collect();
                format!("list {}", it.join(" / "))
            }
            Block::Para { text, .. } => format!("p {text}"),
            Block::Image { images, .. } => format!("image {}", images.len()),
            Block::Table { head, rows, .. } => format!("table {} {}", head.join("|"), rows.len()),
        })
        .collect()
}

#[test]
fn code_fences_follow_one_rule() {
    // Both marks work, and the other mark is text inside the block.
    assert_eq!(shape("~~~\n# no\n```\n~~~\n# yes"), ["code # no\n```", "h1 yes"]);
    // A block with four marks holds a line with three.
    assert_eq!(shape("````md\n```\nx\n```\n````\nend"), ["code ```\nx\n```", "p end"]);
    // A closing fence has no text after it.
    assert_eq!(shape("```\na\n```js\nb\n```\nend"), ["code a\n```js\nb", "p end"]);
    // Backticks after the marks make it inline code in a paragraph.
    assert_eq!(shape("```npm i```\n\nend"), ["p ```npm i```", "p end"]);
    // A block without its end goes to the end of the note.
    assert_eq!(shape("a\n```\nb\n\n# c"), ["p a", "code b\n\n# c"]);
    assert_eq!(shape("```\n```\n```\nx\n```"), ["code ", "code x"]);
}

#[test]
fn code_in_a_list_item_loses_the_indent_of_its_fence() {
    assert_eq!(shape("1. a\n   ```sh\n   if x\n     y\n   ```\n2. b"), ["list 1. a", "code if x\n  y", "list 2. b"]);
    assert_eq!(shape("- a\n\t~~~\n\tx\n\t~~~"), ["list - a", "code x"]);
    // The fence can follow the marker of the item.
    assert_eq!(shape("- ```js\n  let a = 1;\n  ```\n- b\n\nend"), ["list - ", "code let a = 1;", "list - b", "p end"]);
}

#[test]
fn headings_tags_words_and_tables_read_the_same_code_blocks() {
    let t = "~~~\n# no\n#nei\n| a |\n|---|\n~~~\n# yes\n#ja";
    assert_eq!(md::headings(t).iter().map(|h| h.text.as_str()).collect::<Vec<_>>(), ["yes"]);
    assert_eq!(md::note_tags(t), ["ja"]);
    assert_eq!(md::words(t), 2);
    let t = "````\n```\n# no\n#nei\n````\nyes #ja";
    assert!(md::headings(t).is_empty());
    assert_eq!(md::note_tags(t), ["ja"]);
    assert_eq!(md::words(t), 2);
    // Inline code with three marks opens no block.
    let t = "```a b``` c\n# yes\n#ja";
    assert_eq!(md::headings(t).len(), 1);
    assert_eq!(md::note_tags(t), ["ja"]);
    assert_eq!(md::words(t), 5);
    // A block without its end holds the rest of the note.
    assert_eq!(md::words("a\n```\nb c"), 1);
}

#[test]
fn a_number_in_a_paragraph_is_text() {
    // Only 1 starts a list under the lines of a paragraph, so a year or a date stays text.
    assert_eq!(shape("Vi startet i\n2026. Det var kaldt.\n17. mai kom."), ["p Vi startet i\n2026. Det var kaldt.\n17. mai kom."]);
    assert_eq!(shape("Tekst\n1. a\n2. b"), ["p Tekst", "list 1. a / 2. b"]);
    assert_eq!(shape("Tekst\n- a"), ["p Tekst", "list - a"]);
    assert_eq!(shape("# H\n2026. a"), ["h1 H", "list 2026. a"]);
    // A number of ten digits is no list number.
    assert_eq!(shape("4712345678. a"), ["p 4712345678. a"]);
}

#[test]
fn a_new_number_goes_only_to_the_items_of_the_list() {
    let renumbered = |t: &str, at: usize| {
        let mut out = t.to_string();
        for (r, n) in md::renumber(t, at).into_iter().rev() {
            out.replace_range(r, &n);
        }
        out
    };
    for (t, at) in [
        // The year is text of the paragraph above the list.
        ("Vi startet i\n2026. Det var kaldt.\n1. en\n2. to", 2),
        // The number is code.
        ("1. a\n   ```\n5. x\n   ```\n2. b", 0),
        ("1. a\n   ```\n5. x\n   ```\n2. b", 2),
        ("```\n1. a\n1. b\n```", 1),
        // Another mark after the number starts another list.
        ("1. a\n1) b", 1),
        // A table ends the list.
        ("1. a\n| x |\n|---|\n1. b", 0),
    ] {
        assert_eq!(renumbered(t, at), t, "line {at}");
    }
    assert_eq!(renumbered("1. a\n   ```\n1. x\n   ```\n1. b", 0), "1. a\n   ```\n1. x\n   ```\n2. b");
}

#[test]
fn a_numbered_list_counts_on_over_blank_lines_and_indented_text() {
    assert_eq!(shape("1. a\n\n1. b\n\n   more\n\n1. c"), ["list 1. a", "list 2. b", "p more", "list 3. c"]);
    assert_eq!(shape("1. a\n   ```\n   x\n   ```\n1. b"), ["list 1. a", "code x", "list 2. b"]);
    assert_eq!(shape("1. a\n\n   1. x\n\n   1. y\n\n1. b"), ["list 1. a", "list   1. x", "list   2. y", "list 2. b"]);
    // Text at the start of a line, a heading or another mark ends the list.
    assert_eq!(shape("1. a\n\nText\n\n1. b"), ["list 1. a", "p Text", "list 1. b"]);
    assert_eq!(shape("1. a\n# H\n1. b"), ["list 1. a", "h1 H", "list 1. b"]);
    assert_eq!(shape("1. a\n\n1) b"), ["list 1. a", "list 1) b"]);
    assert_eq!(shape("1. a\n\n- b\n\n1. c"), ["list 1. a", "list - b", "list 1. c"]);
}

/// Presses keys in the editor of an open app. `|` marks the caret before and after.
fn press(rt: &mut Runtime<App>, note: &str, keys: &[KeyEvent]) -> String {
    let caret = note.find('|').unwrap();
    rt.update(|s, tx| {
        let a = s.active.clone().unwrap();
        s.set_text(&a, note.replacen('|', "", 1));
        s.cur_edit().set_selection(caret, caret);
        s.focus_editor(tx);
    });
    rt.frame(1.0 / 60.0);
    for k in keys {
        rt.key(k.clone());
        rt.frame(1.0 / 60.0);
    }
    let mut out = String::new();
    rt.update(|s, _| {
        out = s.active_text().to_string();
        out.insert(s.cur_edit().focus, '|');
    });
    out
}

#[test]
fn enter_goes_on_only_in_a_list() {
    let enter = [KeyEvent { key: Key::Enter, mods: Mods::default() }];
    with_app("enter", "", |rt| {
        for (before, after) in [
            ("- a|", "- a\n- |"),
            ("- a|b", "- a\n- |b"),
            ("  * [x] a|", "  * [x] a\n  * [ ] |"),
            ("1) a|\n2) b", "1) a\n2) |\n3) b"),
            ("- a\n- |", "- a\n|"),
            // A rule, a line of code and a year in a paragraph are no list items.
            ("- - -|", "- - -\n|"),
            ("* * *|", "* * *\n|"),
            ("```\n- a|\n```", "```\n- a\n|\n```"),
            ("~~~\n1. a|\n1. b\n~~~", "~~~\n1. a\n|\n1. b\n~~~"),
            ("Vi startet i\n2026. Det|", "Vi startet i\n2026. Det\n|"),
        ] {
            assert_eq!(press(rt, before, &enter), after);
        }
    });
}

/// The tokens of a text as short tags: `<b>` bold, `<i>` italic, `<s>` strike, `<c>` code, `<a>`
/// link, `<w>` note link, `<img>` image and `<t>` tag.
fn html(s: &str) -> String {
    fn walk(s: &str, r: std::ops::Range<usize>, mut tokens: &[Token], out: &mut String) {
        let mut last = r.start;
        while let Some(t) = tokens.first() {
            out.push_str(&s[last..t.range.start]);
            last = t.range.end;
            let own;
            (own, tokens) = tokens[1..].split_at(md::inside(tokens));
            let (tag, url) = match t.kind {
                Tok::Escape => ("", ""),
                Tok::Bold => ("b", ""),
                Tok::Italic => ("i", ""),
                Tok::Strike => ("s", ""),
                Tok::Code => ("c", ""),
                Tok::Tag => ("t", ""),
                Tok::Link => ("a", t.url.as_str()),
                Tok::Image => ("img", t.url.as_str()),
                Tok::Wiki => ("w", t.url.as_str()),
            };
            if tag.is_empty() {
                out.push_str(&s[t.inner.clone()]);
                continue;
            }
            *out += &if url.is_empty() { format!("<{tag}>") } else { format!("<{tag} {url}>") };
            walk(s, t.inner.clone(), own, out);
            *out += &format!("</{tag}>");
        }
        out.push_str(&s[last..r.end]);
    }
    let mut out = String::new();
    walk(s, 0..s.len(), &md::inline_tokens(s), &mut out);
    out
}

#[test]
fn inline_marks_nest() {
    for (text, want) in [
        ("***a***", "<i><b>a</b></i>"),
        ("**a *b* c**", "<b>a <i>b</i> c</b>"),
        ("*a **b** c*", "<i>a <b>b</b> c</i>"),
        ("***a* b**", "<b><i>a</i> b</b>"),
        ("***a** b*", "<i><b>a</b> b</i>"),
        ("**a __b__ c**", "<b>a <b>b</b> c</b>"),
        ("_a **b** c_", "<i>a <b>b</b> c</i>"),
        ("~~a **b** c~~", "<s>a <b>b</b> c</s>"),
        ("**a ~~b~~**", "<b>a <s>b</s></b>"),
        ("*a**b*", "<i>a**b</i>"),
        ("**`a*`**", "<b><c>a*</c></b>"),
        ("**[[A]] #b**", "<b><w A>A</w> <t>#b</t></b>"),
        // The marks of a paragraph can be on two lines.
        ("**a\nb** c", "<b>a\nb</b> c"),
        // The nearest marks pair, and the rest is text.
        ("**a *b**", "*<i>a <i>b</i></i>"),
        ("**a *b*", "**a <i>b</i>"),
        ("*a ~~b* c~~", "<i>a ~~b</i> c~~"),
        ("**a", "**a"),
        ("a**", "a**"),
    ] {
        assert_eq!(html(text), want, "{text}");
    }
}

#[test]
fn marks_that_are_text_stay() {
    for text in [
        "snake_case_name", "små_øre_ål", "a__b__c", "2 * 3 * 4", "2 ** 3 ** 4", "*", "a * b", "5*", "** a **", "_ a _", "~~ a ~~", "~a~", "~~~a~~~", "* * *",
        "https://docs.python.org/3/library/__main__.html", "https://x.io/a_b_c?d=*e*", "(http://x.io/_a_)", "[a]", "[a] (b)", "[a]()", "[](b)", "[a](b c)", "[[]]", "[[ ]]", "[[a\nb]]",
        "a#b", "#1", "å#b", "&#38;", "/#a", "``", "`a", "```a``",
    ] {
        assert_eq!(html(text), text);
    }
    // Marks beside a letter are marks, also after a colon and before a bracket.
    assert_eq!(html("**Pris:**100 kr"), "<b>Pris:</b>100 kr");
    assert_eq!(html("ord**(note)**"), "ord<b>(note)</b>");
    assert_eq!(html("«**sitat**»"), "«<b>sitat</b>»");
    assert_eq!(html("blå**bær**tur"), "blå<b>bær</b>tur");
    assert_eq!(html("👍**a**👍"), "👍<b>a</b>👍");
    assert_eq!(html("**https://x.io/_a_**"), "<b>https://x.io/_a_</b>");
}

#[test]
fn a_backslash_makes_a_mark_text() {
    for (text, want) in [
        ("\\*a\\*", "*a*"),
        ("\\_a\\_ \\#b \\[c](d) \\`e\\`", "_a_ #b [c](d) `e`"),
        ("\\**a*", "*<i>a</i>"),
        ("**a\\***", "<b>a*</b>"),
        ("\\\\*a*", "\\<i>a</i>"),
        ("[a\\]b](c)", "<a c>a]b</a>"),
        // Only a mark takes the backslash.
        ("C:\\temp\\å", "C:\\temp\\å"),
        ("a\\", "a\\"),
        ("`\\*`", "<c>\\*</c>"),
    ] {
        assert_eq!(html(text), want, "{text}");
    }
}

#[test]
fn code_spans_end_at_as_many_backticks() {
    for (text, want) in [
        ("`a`", "<c>a</c>"),
        ("``a ` b``", "<c>a ` b</c>"),
        ("`` `a` ``", "<c>`a`</c>"),
        ("```npm i```", "<c>npm i</c>"),
        ("` a `", "<c>a</c>"),
        ("` a`", "<c> a</c>"),
        ("` `", "<c> </c>"),
        ("`a``b`", "<c>a``b</c>"),
        ("`**a** [b](c)`", "<c>**a** [b](c)</c>"),
        ("**a `b** c`", "**a <c>b** c</c>"),
    ] {
        assert_eq!(html(text), want, "{text}");
    }
}

#[test]
fn links_take_every_address() {
    for (text, want) in [
        ("[a](https://x.io)", "<a https://x.io>a</a>"),
        ("[Å](https://no.wikipedia.org/wiki/Å) og [à](b/à.md)", "<a https://no.wikipedia.org/wiki/Å>Å</a> og <a b/à.md>à</a>"),
        ("[Rust](https://en.wikipedia.org/wiki/Rust_(programming_language)) x", "<a https://en.wikipedia.org/wiki/Rust_(programming_language)>Rust</a> x"),
        ("([a](b))", "(<a b>a</a>)"),
        ("[a](b \"Title (1)\") c", "<a b>a</a> c"),
        ("[a](b 'T') [a](b (T))", "<a b>a</a> <a b>a</a>"),
        ("[a](<b c>) [a]( b )", "<a b c>a</a> <a b>a</a>"),
        ("[a](b\\)c)", "<a b)c>a</a>"),
        ("[a](b_c_d) _e_", "<a b_c_d>a</a> <i>e</i>"),
        // Marks, code and images show in the text of a link. A tag in it is part of the link.
        ("[**a** `b` #c](d)", "<a d><b>a</b> <c>b</c> #c</a>"),
        ("[![alt](a.png)](b)", "<a b><img a.png>alt</img></a>"),
        ("[a [b] c](d)", "<a d>a [b] c</a>"),
        ("[a [b](c) d](e)", "[a <a c>b</a> d](e)"),
        ("**[a](b)**", "<b><a b>a</a></b>"),
        ("*a [b*](c)", "*a <a c>b*</a>"),
        ("![a *b*](c.png) ![](d.png) ![a](<e f.png>)", "<img c.png>a <i>b</i></img> <img d.png></img> <img e f.png>a</img>"),
        // Embeds of images, and links to notes.
        ("a ![[Photos/cat.jpg|300]] b", "a <img Photos/cat.jpg>cat</img> b"),
        ("![[A]] [[A|b]] [[ A ]] [[A|]] [[A\\|b]]", "!<w A>A</w> <w A>b</w> <w A>A</w> <w A>A</w> <w A>b</w>"),
        ("[[[A]]]", "[<w A>A</w>]"),
        ("[[A]](b)", "<w A>A</w>(b)"),
        ("[a [[B]] c](d)", "[a <w B>B</w> c](d)"),
    ] {
        assert_eq!(html(text), want, "{text}");
    }
}

#[test]
fn tags_take_letters_of_every_language() {
    assert_eq!(html("#blåbær, #øl og **#tur/fjell-1**"), "<t>#blåbær</t>, <t>#øl</t> og <b><t>#tur/fjell-1</t></b>");
    assert_eq!(html("#bla\u{30a}ba\u{301}r. _#a_ #日本"), "<t>#bla\u{30a}ba\u{301}r</t>. <i><t>#a</t></i> <t>#日本</t>");
    // The list of tags has the tags that the preview draws, and no address or code.
    assert_eq!(md::note_tags("#Blåbær #øl **#tur**\n[a](#del) https://x.io/#b `#c` \\#d #e_ #ØL"), ["blåbær", "øl", "tur", "e"]);
}

#[test]
fn the_outline_shows_headings_without_marks() {
    let text = "# my_function_name\n## **Bold** `code_1` [link](https://x.io)\n### See [[Old note|the note]] 2 * 3\n# ![logo](a.png) \\*Site\\*";
    let shown: Vec<String> = md::headings(text).into_iter().map(|h| h.text).collect();
    assert_eq!(shown, ["my_function_name", "Bold code_1 link", "See the note 2 * 3", "logo *Site*"]);
}

#[test]
fn a_heading_line_has_marks_a_space_and_text() {
    for (line, want) in [
        ("# Tittel", "h1 Tittel"),
        ("## Tittel ##", "h2 Tittel"),
        ("## Tittel ##  ", "h2 Tittel"),
        ("# C#", "h1 C#"),
        ("# a # b", "h1 a # b"),
        ("   # Tre", "h1 Tre"),
        ("###### Seks", "h3 Seks"),
        ("####### Sju", "p ####### Sju"),
        ("#tag", "p #tag"),
        ("#", "p #"),
        ("# ", "h1 "),
        ("## ##", "h2 "),
    ] {
        assert_eq!(shape(line), [want], "{line}");
    }
    // Four spaces make no heading, and the outline leaves an empty heading out.
    assert!(!shape("    # a")[0].starts_with('h'));
    let t = "# \n## En ##\n# C#\n  # To";
    assert_eq!(md::headings(t).iter().map(|h| (h.level, h.text.as_str(), h.line)).collect::<Vec<_>>(), [(2, "En", 1), (1, "C#", 2), (1, "To", 3)]);
}

#[test]
fn a_line_of_images_takes_every_address() {
    let image = |l: &str| md::image_line(l).map(|v| v.into_iter().map(|i| format!("{}={}", i.alt, i.src)).collect::<Vec<_>>().join(" "));
    for (line, want) in [
        ("![x](https://en.wikipedia.org/wiki/File_(1).png)", "x=https://en.wikipedia.org/wiki/File_(1).png"),
        ("![Å](bilder/blå.png \"Blå (himmel)\")", "Å=bilder/blå.png"),
        ("![](<med mellomrom (1).png>)", "=med mellomrom (1).png"),
        ("![a](Bilder/katt%20(1).png) ![[b.jpg]]", "a=Bilder/katt (1).png b=b.jpg"),
        // Other apps write a path with spaces as it is.
        ("![a](my cat.png)", "a=my cat.png"),
    ] {
        assert_eq!(image(line).as_deref(), Some(want), "{line}");
    }
    for line in ["![a]()", "![a](b.png) x", "![[Note]]", "![a", "![a](b.png"] {
        assert_eq!(image(line), None, "{line}");
    }
}

#[test]
fn the_link_at_the_caret_names_a_note() {
    let link = |t: &str| {
        let at = t.find('|').unwrap();
        crate::ui::editor::link_at_caret(&t.replacen('|', "", 1), at)
    };
    assert_eq!(link("se [[Blå|bær]] nå").as_deref(), Some("Blåbær"));
    assert_eq!(link("**se |[[Åre]]** nå").as_deref(), Some("Åre"));
    assert_eq!(link("a\nb [[C]]|").as_deref(), Some("C"));
    assert_eq!(link("[[A]] | [[B]]"), None);
    // A link in code or behind a backslash is text, and an image is no note.
    assert_eq!(link("`[[|A]]`"), None);
    assert_eq!(link("```\n[[|A]]\n```"), None);
    assert_eq!(link("\\[[|A]]"), None);
    assert_eq!(link("[[|cat.png]]"), None);
}

#[test]
fn a_link_to_an_image_makes_no_note() {
    with_app("image-link", "[[cat.png]] [[Ny note]]", |rt| {
        rt.update(|s, tx| {
            let notes = s.files().len();
            s.open_link("cat.png", tx);
            assert_eq!(s.files().len(), notes);
            s.open_link("Ny note", tx);
            assert_eq!(s.files().len(), notes + 1);
        });
    });
}

#[test]
fn marks_go_around_words_and_come_off_again() {
    for (f, before, after) in [
        // Italic in bold comes off again. The marks can be inside each other.
        (Fmt::Italic, "**|word|**", "***|word|***"),
        (Fmt::Italic, "***|word|***", "**|word|**"),
        (Fmt::Bold, "***|word|***", "*|word|*"),
        (Fmt::Italic, "|***word***|", "|**word**|"),
        (Fmt::Bold, "|***word***|", "|*word*|"),
        (Fmt::Strike, "~~**|a|**~~", "**|a|**"),
        (Fmt::Bold, "__|a|__", "|a|"),
        (Fmt::Italic, "_|a|_", "|a|"),
        // Two bold words in the selection are not one bold text.
        (Fmt::Bold, "|**a** b **c**|", "**|**a** b **c**|**"),
        (Fmt::Bold, "**|**a** b **c**|**", "|**a** b **c**|"),
        // The spaces around the words stay outside of the marks.
        (Fmt::Bold, "a| word |b", "a **|word|** b"),
        (Fmt::Bold, "a| |b", "a| |b"),
        // Code with a backtick gets more of them.
        (Fmt::Code, "|a`b|", "``|a`b|``"),
        (Fmt::Code, "``|a`b|``", "|a`b|"),
        (Fmt::Code, "|`a|", "`` |`a| ``"),
        (Fmt::Code, "`` |`a| ``", "|`a|"),
        // Marks that Markdown does not read come off too.
        (Fmt::Bold, "a**|\"b\"|**c", "a|\"b\"|c"),
        // Marks alone are no words.
        (Fmt::Bold, "a |*| b", "a |*| b"),
    ] {
        assert_eq!(act(before, f), after, "{f:?} {before:?}");
    }
}

#[test]
fn marks_go_around_the_text_of_each_line() {
    for (f, before, after) in [
        (Fmt::Bold, "|- a\n- b|", "- |**a**\n- **b**|"),
        (Fmt::Bold, "- |**a**\n- **b**|", "- |a\n- b|"),
        (Fmt::Bold, "|a\n\nb|", "|**a**\n\n**b**|"),
        (Fmt::Bold, "|**a**\nb|", "|**a**\n**b**|"),
        (Fmt::Italic, "|> sitat|", "> *|sitat|*"),
        (Fmt::Bold, "|## Tittel|", "## **|Tittel|**"),
        (Fmt::Strike, "|1. [x] a|", "1. [x] ~~|a|~~"),
        // Code, images and rules stay as they are.
        (Fmt::Bold, "|a\n![x](y.png)\n---\nb|", "|**a**\n![x](y.png)\n---\n**b**|"),
        (Fmt::Italic, "|a\n```\nx\n```\nb|", "|*a*\n```\nx\n```\n*b*|"),
        (Fmt::Bold, "|![x](y.png)|", "|![x](y.png)|"),
        (Fmt::Bold, "```\n|x|\n```", "```\n**|x|**\n```"),
    ] {
        assert_eq!(act(before, f), after, "{f:?} {before:?}");
    }
    // The cells of a table, one by one.
    let t = "| a | b |\n|---|---|\n| c |  |";
    let bold = apply(t, 0, t.len(), Fmt::Bold);
    assert_eq!(format!("{}{}{}", &t[..bold.start], bold.insert, &t[bold.end..]), "| **a** | **b** |\n|---|---|\n| **c** |  |");
}

#[test]
fn the_second_press_ends_the_marked_words() {
    for (f, before, after) in [
        (Fmt::Bold, "**ord|**", "**ord**|"),
        (Fmt::Bold, "**ord |**", "**ord** |"),
        (Fmt::Italic, "*ord|*", "*ord*|"),
        (Fmt::Strike, "- ~~to ord|~~", "- ~~to ord~~|"),
        (Fmt::Code, "`kode|`", "`kode`|"),
        (Fmt::Bold, "***ord|***", "***ord**|*"),
        (Fmt::Italic, "***ord|***", "***ord***|"),
        // Empty marks come and go.
        (Fmt::Bold, "|", "**|**"),
        (Fmt::Bold, "**|**", "|"),
        (Fmt::Italic, "**|**", "***|***"),
        (Fmt::Bold, "***|***", "*|*"),
        (Fmt::Italic, "***|***", "**|**"),
        (Fmt::Italic, "**ord|**", "**ord*|***"),
        // The marks go after the marker of an item.
        (Fmt::Bold, "|- a", "- **|**a"),
        (Fmt::Italic, "#| a", "# *|*a"),
    ] {
        assert_eq!(act(before, f), after, "{f:?} {before:?}");
    }
}

#[test]
fn a_code_block_has_its_fences_on_their_own_lines() {
    for (f, before, after) in [
        (Fmt::Code, "a\n|b\nc\n|d", "a\n```\n|b\nc|\n```\nd"),
        (Fmt::Code, "x |y\nz| w", "x \n```\n|y\nz|\n```\n w"),
        (Fmt::Code, "  |a\n  b|", "```\n|  a\n  b|\n```"),
        (Fmt::Code, "|a\n|", "```\n|a|\n```\n"),
        // The second press takes the block away.
        (Fmt::Code, "a\n```\n|b\nc|\n```\nd", "a\n|b\nc|\nd"),
        (Fmt::Code, "|```js\nb\n```|", "|b|"),
        (Fmt::Code, "```\n|b|\n```", "|b|"),
        (Fmt::Code, "```\n|b|\nc\n```", "```\n`|b|`\nc\n```"),
        // A longer fence holds a shorter one.
        (Fmt::Code, "|a\n```\nb\n```|", "````\n|a\n```\nb\n```|\n````"),
        (Fmt::Code, "````\n|a\n```\nb\n```|\n````", "|a\n```\nb\n```|"),
    ] {
        assert_eq!(act(before, f), after, "{f:?} {before:?}");
    }
}

#[test]
fn a_link_keeps_its_text_and_its_address() {
    for (f, before, after) in [
        // Only one whole address is the address of the link.
        (Fmt::Link, "|https://x.io is nice|", "[https://x.io is nice](|url|)"),
        (Fmt::Link, "|https://en.wikipedia.org/wiki/Rust_(programming_language)|", "[|](https://en.wikipedia.org/wiki/Rust_(programming_language))"),
        (Fmt::Link, "|https://x.io/a)|", "[|](<https://x.io/a)>)"),
        (Fmt::Link, "a| docs |b", "a [docs](|url|) b"),
        (Fmt::Link, "|[1]|", "[\\[1\\]](|url|)"),
        (Fmt::Link, "|a [b] c|", "[a [b] c](|url|)"),
        (Fmt::Link, "|C:\\a\\|", "[C:\\a\\\\](|url|)"),
        (Fmt::Link, "|a\nb|", "[a\nb](|url|)"),
        // The second press gives the text back.
        (Fmt::Link, "[docs](|url|)", "|docs|"),
        (Fmt::Link, "[|docs|](https://x.io)", "|docs|"),
        (Fmt::Link, "|[docs](https://x.io)|", "|docs|"),
        (Fmt::Link, "[\\[1\\]](|url|)", "|[1]|"),
        (Fmt::Link, "[a\nb](|url|)", "|a\nb|"),
        (Fmt::Link, "[|](url)", "|"),
        (Fmt::Link, "[|](<https://x.io/a)>)", "|https://x.io/a)|"),
        (Fmt::Wiki, "a| Plan |b", "a [[|Plan|]] b"),
        (Fmt::Wiki, "|[[Plan]]|", "|Plan|"),
        (Fmt::Wiki, "[[|]]", "|"),
    ] {
        assert_eq!(act(before, f), after, "{f:?} {before:?}");
    }
}

#[test]
fn line_marks_keep_the_indent_and_the_text() {
    for (f, before, after) in [
        // Items stay at their level.
        (Fmt::Bullet, "- a\n  - |b", "- a\n  |b"),
        (Fmt::Number, "- a\n  - |b", "- a\n  1. |b"),
        (Fmt::Task, "  - |b", "  - [ ] |b"),
        (Fmt::Bullet, "  |b", "  - |b"),
        (Fmt::Heading, "  - |b", "# |b"),
        (Fmt::Heading, "   |b", "# |b"),
        (Fmt::Bullet, "|1. a\n   1. b\n   2. c\n2. d|", "|- a\n   - b\n   - c\n- d|"),
        (Fmt::Number, "|- a\n   - b\n   - c\n- d|", "|1. a\n   1. b\n   2. c\n2. d|"),
        // Every marker counts.
        (Fmt::Number, "1) |a", "|a"),
        (Fmt::Bullet, "1) |a", "- |a"),
        (Fmt::Task, "* [x] |a", "|a"),
        (Fmt::Task, "1. [ ] |a", "|a"),
        (Fmt::Bullet, "* [x] |a", "- |a"),
        (Fmt::Bullet, "-   |a", "|a"),
        (Fmt::Bullet, "+ |a", "|a"),
        // A quote becomes a list, and a list in a quote stays in it.
        (Fmt::Bullet, "> |a", "- |a"),
        (Fmt::Heading, ">|a", "# |a"),
        (Fmt::Bullet, "> - |a", "> |a"),
        (Fmt::Number, "> - |a", "> 1. |a"),
        (Fmt::Quote, "> - |a", "- |a"),
        (Fmt::Quote, ">> |a", "> |a"),
        (Fmt::Quote, ">|a", "|a"),
        (Fmt::Quote, "|a\n\nb|", "|> a\n\n> b|"),
        // A year in a paragraph is text, and stays.
        (Fmt::Bullet, "Vi startet i\n20|26. Det", "Vi startet i\n- 20|26. Det"),
        (Fmt::Heading, "Vi startet i\n20|26. Det", "Vi startet i\n# 20|26. Det"),
        // The caret stays in the text of the line.
        (Fmt::Task, "|- a", "- [ ] |a"),
        (Fmt::Bullet, "|- [ ] a", "- |a"),
        (Fmt::Bullet, "|", "- |"),
        (Fmt::Task, "a\n|", "a\n- [ ] |"),
        (Fmt::Bullet, "|- a\n|b", "|a|\nb"),
    ] {
        assert_eq!(act(before, f), after, "{f:?} {before:?}");
    }
}

/// Random numbers from a fixed seed, so a failure comes back on each run.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }

    /// Up to 11 pieces: marks of Markdown and HTML, letters of 1 to 4 bytes and line breaks.
    fn text(&mut self) -> String {
        (0..self.below(12)).map(|_| self.pick(PIECES)).collect()
    }

    /// A place between two letters.
    fn place(&mut self, t: &str) -> usize {
        let i = self.below(t.len() + 1);
        (0..=i).rev().find(|&i| t.is_char_boundary(i)).unwrap_or(0)
    }
}

const PIECES: &[&str] = &[
    "*", "**", "***", "_", "__", "~~", "~", "`", "``", "```", "~~~", "[", "]", "(", ")", "[[", "]]", "](", "|", "\\", "!", "\"", "#", "# ", "## ", "> ", ">", "- ", "* ", "+ ", "1. ", "3) ", "2026. ", "[ ] ", "[x] ", "---",
    "|---|---|", "| a | b |", "\n", "\n", "\n", "\n\n", "\r\n", " ", " ", "  ", "\t", "a", "ord", "blåbær", "Ø", "€", "🙂", "👩\u{1f3fd}\u{200d}💻", "a\u{30a}", "İ", "ẞ", "#tag", "[[Note|n]]", "![a](b.png)", "https://x.io/a_(b)",
    "http://", ".", ",", "&amp;", "<b>", "</b>", "<p>", "<li>", "<td>", "<a href=\"x\">", "\u{a0}",
];

#[test]
fn every_toolbar_action_goes_on_and_off() {
    let mut r = Rng(20_261_222);
    for _ in 0..500 {
        // Random marks: each edit is right, whatever it does.
        let t = r.text();
        let (a, b) = (r.place(&t), r.place(&t));
        for f in ACTIONS {
            applied(&t, &apply(&t, a, b, f));
        }
    }
    let twice = |t: &str, a: usize, b: usize, f: Fmt, presses: usize| {
        let (mut t, mut sel) = (t.to_string(), (a, b));
        for _ in 0..presses {
            let e = apply(&t, sel.0, sel.1, f);
            t.replace_range(e.start..e.end, &e.insert);
            sel = e.sel;
        }
        t
    };
    for _ in 0..300 {
        // Words in lines of one type: the second press gives the text back.
        let mark = r.pick(&["", "", "- ", "  - ", "1. ", "- [ ] ", "> ", "## "]);
        let lines: Vec<String> = (0..1 + r.below(3))
            .map(|_| {
                let words: Vec<&str> = (0..1 + r.below(4)).map(|_| r.pick(&["ord", "blåbær", "Ø", "5", "🙂", "👩\u{1f3fd}\u{200d}💻", "a\u{30a}", "snake_case", "C#", "2.5", "e-post", "«ja»"])).collect();
                format!("{mark}{}", words.join(" "))
            })
            .collect();
        let t = lines.join(r.pick(&["\n", "\n\n"]));
        let (first, last) = (mark.len(), t.len());
        for f in [Fmt::Bold, Fmt::Italic, Fmt::Strike] {
            assert_eq!(twice(&t, first, last, f, 2), t, "{f:?}");
        }
        if lines.len() > 1 {
            assert_eq!(twice(&t, 0, last, Fmt::Code, 2), t);
        }
        // A part of the first line, from any place to any place.
        let ln = &lines[0][mark.len()..];
        let (a, b) = (first + r.place(ln), first + r.place(ln));
        // A `_` at the end of the selection can become a mark beside the new one.
        let own = t[a.min(b)..a.max(b)].trim();
        for f in [Fmt::Bold, Fmt::Italic, Fmt::Strike, Fmt::Link, Fmt::Wiki].into_iter().filter(|_| !own.starts_with('_') && !own.ends_with('_')) {
            assert_eq!(twice(&t, a, b, f, 2), t, "{f:?} from {a} to {b}");
        }
        for f in [Fmt::Bullet, Fmt::Number, Fmt::Task, Fmt::Quote] {
            let once = twice(&t, a, last, f, 1);
            assert_eq!(twice(&t, a, last, f, 3), once, "{f:?} in {t:?}");
            if mark.is_empty() {
                assert_eq!(twice(&t, a, last, f, 2), t, "{f:?}");
            }
        }
        if mark.is_empty() {
            assert_eq!(twice(&t, a, last, Fmt::Heading, 4), t);
        }
    }
}

#[test]
fn the_shortcuts_do_the_same_as_the_buttons() {
    with_app("shortcuts", "- ord her", |rt| {
        rt.on_key = Some(crate::keys::on_key);
        for (c, once) in [('b', "- **ord** her"), ('i', "- *ord* her")] {
            // From the start of the item to the space after the word.
            rt.update(|s, _| s.cur_edit().set_selection(0, 6));
            for want in [once, "- ord her", once, "- ord her"] {
                rt.key(KeyEvent { key: Key::Command(c), mods: Mods { cmd: true, ..Mods::default() } });
                rt.frame(1.0 / 60.0);
                rt.update(|s, _| assert_eq!(s.active_text(), want));
            }
        }
    });
}
