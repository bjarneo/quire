//! Speed: tests that count work. The number of times a function runs is the same on each
//! computer, and a time is not.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit, Tx};

use crate::app::{App, Mode, Panel};

thread_local! {
    static RUNS: RefCell<HashMap<&'static str, usize>> = RefCell::default();
}

/// Counts one run of the function `name`, on this thread.
pub(crate) fn ran(name: &'static str) {
    RUNS.with_borrow_mut(|r| *r.entry(name).or_default() += 1);
}

/// How often the function `name` ran on this thread.
pub(crate) fn runs(name: &str) -> usize {
    RUNS.with_borrow(|r| r.get(name).copied().unwrap_or(0))
}

thread_local! {
    /// Where the editor drew its caret: x, y, width and height.
    static CARET: std::cell::Cell<[f32; 4]> = const { std::cell::Cell::new([0.0; 4]) };
}

/// The app's view, which also counts its runs and notes the place of the caret.
fn view(s: &App, cx: &mut rune::Cx<App>) -> rune::El {
    ran("view");
    if let Some(c) = cx.caret("editor") {
        CARET.set(c);
    }
    crate::ui::view(s, cx)
}

/// The app in its own empty home, with a folder of notes open.
struct Bench {
    rt: Runtime<App>,
    dir: PathBuf,
    _env: std::sync::MutexGuard<'static, ()>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn open(name: &str, notes: &[(&str, &str)]) -> Bench {
    let env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("quire-speed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: the ENV lock keeps other tests that read these variables out.
    unsafe {
        std::env::set_var("HOME", &dir);
        std::env::set_var("XDG_CONFIG_HOME", dir.join("cfg"));
        std::env::set_var("XDG_DATA_HOME", dir.join("data"));
    }
    let root = dir.join("notes");
    for (p, t) in notes {
        let p = root.join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }
    let mut rt = Runtime::new(crate::app::init(), view, (1280.0, 800.0), Env { system_dark: false, scale: 1.0 });
    rt.update(|s, tx| {
        s.mode = Mode::Source;
        s.open_vault(root.clone(), tx);
        // The tests give the changes from other programs, not the folder.
        s.watcher = Some(crate::watch::Watcher::idle());
    });
    Bench { rt, dir, _env: env }
}

impl Bench {
    fn settle(&mut self) {
        for _ in 0..60 {
            self.rt.frame(1.0 / 60.0);
        }
    }

    /// Changes the state and draws the next frame, as a handler does.
    fn update(&mut self, f: impl FnOnce(&mut App, &mut Tx)) {
        self.rt.update(f);
        self.rt.frame(1.0 / 60.0);
    }

    /// How often each of `names` runs while `f` works.
    fn count<const N: usize>(&mut self, names: [&str; N], f: impl FnOnce(&mut Self)) -> [usize; N] {
        let before = names.map(runs);
        f(self);
        std::array::from_fn(|i| runs(names[i]) - before[i])
    }

    /// Clicks an element and gives the height it is at.
    fn click(&mut self, key: &str) -> f32 {
        let (x, y) = self.rt.find(key).unwrap_or_else(|| panic!("there is no {key}"));
        self.rt.pointer_move(x, y);
        self.rt.pointer_down(x, y);
        self.rt.frame(1.0 / 60.0);
        self.rt.pointer_up(x, y);
        self.settle();
        y
    }

    fn rect(&self, key: &str) -> [f32; 4] {
        self.rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("there is no {key}")).rect
    }

    /// Puts the caret at byte `at` of the open note and gives the place where it draws.
    fn caret_at(&mut self, at: usize) -> [f32; 4] {
        self.update(|s, tx| {
            s.cur_edit().set_selection(at, at);
            s.focus_editor(tx);
        });
        for _ in 0..4 {
            self.rt.frame(1.0 / 60.0);
        }
        CARET.get()
    }

    /// Draws the same folder with the same settings in a new app, and checks that this app
    /// draws the same page in the same colours.
    fn same_as_a_new_app(&mut self, what: &str) {
        self.settle();
        self.rt.state.flush_notes();
        self.rt.state.writer.wait(std::time::Duration::from_secs(5));
        let s = &self.rt.state;
        let (settings, mode, active, root) = (s.settings().clone(), s.mode, s.active.clone().unwrap(), s.vault.as_ref().unwrap().path.clone());
        let mut new = Runtime::new(crate::app::init(), view, (1280.0, 800.0), Env { system_dark: false, scale: 1.0 });
        new.update(|s, tx| {
            s.persist.settings = settings;
            s.mode = mode;
            s.open_vault(root, tx);
            s.open_file(&active, None, tx);
        });
        for _ in 0..60 {
            new.frame(1.0 / 60.0);
        }
        // The caret blinks and has no width, so it stays out. The tabs and the place of the caret
        // in the status line differ between the two apps, so only the note counts.
        let [x, y, w, h] = self.rect("doc-scroll");
        let drawn = |rt: &Runtime<App>| -> Vec<String> {
            let page = |i: &&rune::render::Instance| i.rect[2] > 2.5 && i.rect[0] >= x && i.rect[0] < x + w - 44.0 && i.rect[1] >= y && i.rect[1] < y + h;
            rt.instances.iter().filter(page).map(|i| format!("{:.1?} {:.3?}", i.rect, i.fill)).collect()
        };
        let (here, there) = (drawn(&self.rt), drawn(&new));
        assert!(there.len() > 20, "{what}: the page has {} parts", there.len());
        let differ = here.iter().zip(&there).position(|(a, b)| a != b);
        assert!(differ.is_none() && here.len() == there.len(), "{what}: part {differ:?} is {:?}, and a new app draws {:?}", differ.map(|i| &here[i]), differ.map(|i| &there[i]));
    }

    fn type_text(&mut self, t: &str) {
        self.rt.key(KeyEvent { key: Key::Text(t.into()), mods: Mods::default() });
        self.rt.frame(1.0 / 60.0);
    }
}

#[test]
fn the_panels_read_no_note_in_a_folder_that_did_not_change() {
    let notes: Vec<(String, String)> = (0..40).map(|i| (format!("Notat {i}.md"), format!("# {i}\n\n[[Notat 0]] #merke"))).collect();
    let notes: Vec<(&str, &str)> = notes.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let mut b = open("panels", &notes);
    b.update(|s, tx| {
        s.open_file("Notat 0.md", None, tx);
        s.left_panel = Panel::Search;
        s.persist.right_open = true;
    });
    b.settle();
    assert!(b.rt.find("bl-38").is_some(), "the outline lists the 39 notes that link here");
    assert!(b.rt.find("tag-merke").is_some());

    let names = ["note_links", "note_tags"];
    let quiet = b.count(names, |b| {
        for _ in 0..100 {
            b.update(|_, _| {});
        }
    });
    assert_eq!(quiet, [0, 0], "100 frames without a change");
    let key = b.count(names, |b| b.type_text("a"));
    assert_eq!(key, [0, 1], "a key press reads the open note, and its links cannot change this list");
    let other = b.count(names, |b| {
        b.update(|s, tx| {
            s.open_file("Notat 7.md", None, tx);
        });
    });
    assert_eq!(other, [1, 0], "another note: only the note that changed is read again");
}

#[test]
fn the_panels_follow_every_kind_of_change() {
    let mut b = open("follow", &[("Å.md", "[[Ø]] #hav"), ("Ø.md", "[[Å]] #hav"), ("Mappe/Tur.md", "[[Å]] [[Mappe/Tur]] #tur"), ("Hemmelig.md", "[[Å]] #skjult")]);
    let check = |b: &mut Bench, what: &str, tags: &[(&str, usize)], links: &[&str]| {
        b.update(|_, _| {});
        let f = &b.rt.state.vault.as_ref().unwrap().files;
        f.assert_not_stale();
        let tags: Vec<(String, usize)> = tags.iter().map(|(t, n)| (t.to_string(), *n)).collect();
        assert_eq!(*f.tags(), tags, "{what}");
        let active = b.rt.state.active.clone().unwrap();
        let linked: Vec<String> = f.backlinks(&active).iter().map(|(p, _)| p.clone()).collect();
        assert_eq!(linked, links, "{what}");
        assert_eq!(b.rt.find(&format!("bl-{}", links.len().max(1) - 1)).is_some(), !links.is_empty(), "{what}");
        assert!(b.rt.find(&format!("bl-{}", links.len())).is_none(), "{what}");
    };
    b.update(|s, tx| {
        s.left_panel = Panel::Search;
        s.persist.right_open = true;
        s.open_file("Å.md", None, tx);
    });
    check(&mut b, "at the start", &[("hav", 2), ("skjult", 1), ("tur", 1)], &["Hemmelig.md", "Mappe/Tur.md", "Ø.md"]);

    b.update(|s, tx| {
        s.open_file("Ø.md", None, tx);
        s.cur_edit().replace_text("ingen lenke #ny");
        s.after_edit();
    });
    b.update(|s, tx| {
        s.open_file("Å.md", None, tx);
    });
    check(&mut b, "after an edit", &[("hav", 1), ("ny", 1), ("skjult", 1), ("tur", 1)], &["Hemmelig.md", "Mappe/Tur.md"]);

    b.update(|s, tx| {
        s.start_rename(tx);
        s.renaming = Some(TextEdit::new("Ærlig"));
        s.commit_rename(tx);
    });
    assert_eq!(b.rt.state.files()["Hemmelig.md"], "[[Ærlig]] #skjult");
    check(&mut b, "after a rename", &[("hav", 1), ("ny", 1), ("skjult", 1), ("tur", 1)], &["Hemmelig.md", "Mappe/Tur.md"]);

    b.update(|s, tx| {
        s.open_file("Mappe/Tur.md", None, tx);
        s.move_note("Mappe/Tur.md", "", tx);
    });
    assert_eq!(b.rt.state.files()["Tur.md"], "[[Ærlig]] [[Tur]] #tur");
    check(&mut b, "after a move", &[("hav", 1), ("ny", 1), ("skjult", 1), ("tur", 1)], &[]);

    b.update(|s, _| {
        let w = s.watcher.as_ref().unwrap();
        w.inbox.lock().unwrap().changed.push(("Ø.md".into(), "[[tur]] #ute".into()));
        s.writer.wait(std::time::Duration::from_secs(5));
        assert!(s.apply_outside_changes());
    });
    check(&mut b, "after a change from another program", &[("hav", 1), ("skjult", 1), ("tur", 1), ("ute", 1)], &["Ø.md"]);

    b.update(|s, tx| {
        s.open_file("Hemmelig.md", None, tx);
        s.fields.insert("lock-pass".into(), TextEdit::new("passord1"));
        s.fields.insert("lock-repeat".into(), TextEdit::new("passord1"));
        s.lock_note(tx);
        s.open_file("Ærlig.md", None, tx);
    });
    check(&mut b, "after a lock", &[("hav", 1), ("tur", 1), ("ute", 1)], &["Tur.md"]);

    b.update(|s, tx| {
        s.open_file("Hemmelig.md", None, tx);
        s.remove_password(tx);
        s.open_file("Ærlig.md", None, tx);
    });
    check(&mut b, "after the password is gone", &[("hav", 1), ("skjult", 1), ("tur", 1), ("ute", 1)], &["Hemmelig.md", "Tur.md"]);

    b.update(|s, _| s.delete_path("Tur.md"));
    check(&mut b, "after a delete", &[("hav", 1), ("skjult", 1), ("ute", 1)], &["Hemmelig.md"]);
}

#[test]
fn the_search_panel_builds_only_the_results_on_screen() {
    let notes: Vec<(String, String)> = (0..300).map(|i| (format!("Notat {i:03}.md"), format!("# {i}\n\nen linje med blåbær\n\nog {i} blåbær til"))).collect();
    let notes: Vec<(&str, &str)> = notes.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let mut b = open("results", &notes);
    b.update(|s, tx| s.open_search(tx));
    b.settle();
    let [searches, rows] = b.count(["search", "search_result"], |b| b.type_text("blåbær"));
    assert_eq!(searches, 1);
    assert!(rows > 5 && rows < 60, "{rows} rows for a window of 800 points");
    b.settle();
    let [searches, rows] = b.count(["search", "search_result"], |b| {
        for _ in 0..100 {
            b.update(|_, _| {});
        }
    });
    assert_eq!(searches, 0, "100 frames without a change");
    assert!(rows < 100 * 60, "{rows} rows in 100 frames");

    // The last result shows after a scroll, and it opens its own note at the match.
    for _ in 0..80 {
        b.rt.wheel(120.0, 500.0, -1200.0);
        b.rt.frame(1.0 / 60.0);
    }
    b.settle();
    let y = b.click("res-299/hit-1");
    assert!(y > 200.0 && y < 800.0, "the last result is inside the window: {y}");
    let s = &b.rt.state;
    assert_eq!(s.active.as_deref(), Some("Notat 299.md"));
    let e = &s.edits["Notat 299.md"];
    assert_eq!((&e.text[e.anchor..e.focus], e.text[..e.anchor].matches('\n').count()), ("blåbær", 4));
}

#[test]
fn a_search_with_a_letter_that_gets_shorter_in_lower_case_draws() {
    // The Ångström sign has 3 bytes, and its lower case is å with 2 bytes.
    let mut b = open("angstrom", &[("Måling.md", "blåøre\nen \u{212B}ngstrøm")]);
    b.update(|s, tx| {
        s.open_search(tx);
        s.query = TextEdit::new("\u{212B}");
    });
    b.settle();
    assert!(b.rt.find("hit-0").is_some());
}

#[test]
fn a_key_press_in_a_long_note_builds_one_part_of_it() {
    let long: String = (0..3000).map(|i| format!("Linje {i} med **litt** tekst\n")).collect();
    let mut b = open("long", &[("Lang.md", &long)]);
    let [all] = b.count(["source_line"], |b| {
        b.update(|s, tx| {
            s.open_file("Lang.md", None, tx);
        });
        b.settle();
    });
    assert_eq!(all, 3001);
    let at = long.find("Linje 1500 ").unwrap() + 5;
    b.caret_at(at);
    let [quiet] = b.count(["source_line"], |b| {
        for _ in 0..100 {
            b.update(|_, _| {});
        }
    });
    assert_eq!(quiet, 0, "100 frames without a change");
    let [key] = b.count(["source_line"], |b| b.type_text("x"));
    assert!((1..=64).contains(&key), "a key press builds {key} lines");
    assert!(b.rt.state.active_text().contains("\nLinjex 1500 med"));
    let text = |b: &Bench, key: &str| b.rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.text.clone());
    assert_eq!(text(&b, "ln-1500").as_deref(), Some("Linjex 1500 med **litt** tekst"));
    assert_eq!(text(&b, "ln-2999").as_deref(), Some("Linje 2999 med **litt** tekst"));
}

/// The caret belongs to a text field with no visible text, and the words come from the lines
/// under it. Both must agree on the place of each letter.
#[test]
fn the_caret_is_on_the_line_that_shows_the_text() {
    let long = "Et langt avsnitt med æ, ø og å som bryter over flere linjer i vinduet. ".repeat(6);
    let mut doc: Vec<String> = [
        "# En overskrift med **fet** skrift",
        "",
        &long,
        "🙂 smil 👩‍👩‍👧 og 🇳🇴 flagg",
        "```rust",
        "let blåbær = \"kode\";",
        "",
        "```",
        "- [ ] en oppgave",
        "- [x] en ferdig oppgave",
        "> et sitat med `kode` og [[En lenke]]",
        "| Navn | Antall |",
        "| --- | ---: |",
        "| Å | 1 |",
        "שלום עולם",
        "etter en linje fra høyre",
        "\tinnrykk",
    ]
    .map(String::from)
    .to_vec();
    // More than one part, so the lines also agree after the first one.
    let block = doc.clone();
    for _ in 0..7 {
        doc.extend(block.iter().cloned());
    }
    let doc = doc.join("\n");
    let mut b = open("caret", &[("Notat.md", &doc)]);
    b.update(|s, tx| {
        s.open_file("Notat.md", None, tx);
    });
    b.settle();
    let mut at = 0;
    for (i, ln) in doc.split('\n').enumerate() {
        // The first two copies, and the last one.
        if i < 34 || i > doc.matches('\n').count() - 17 {
            let start = b.caret_at(at);
            // The fill of a code line is wider than its text, and the text of all lines starts at
            // one edge.
            let [x, _, w, _] = b.rect("ln-0");
            let [_, y, _, h] = b.rect(&format!("ln-{i}"));
            let middle = start[1] + start[3] / 2.0;
            assert!(middle > y && middle < y + h, "line {i} {ln:?} draws at {y} with the height {h}, and its caret is at {middle}");
            let right_to_left = ln.starts_with('ש');
            let edge = if right_to_left { x + w } else { x };
            assert!((start[0] - edge).abs() < 2.0, "line {i} {ln:?} starts at {edge}, and its caret is at {}", start[0]);
            let end = b.caret_at(at + ln.len());
            let [_, y, _, h] = b.rect(&format!("ln-{i}"));
            let middle = end[1] + end[3] / 2.0;
            assert!(middle > y && middle < y + h, "the end of line {i} {ln:?} is outside of it");
        }
        at += ln.len() + 1;
    }
}

/// The lines of the source stay between frames, so each change of the look must reach them.
#[test]
fn the_page_follows_each_change_of_the_look() {
    let doc = "# Blå\n\n**fet** og *kursiv* og `kode` og [[Finnes ikke]] #merke\n\n> sitat\n\n- [x] ferdig\n\n![Et bilde](finnes ikke.png)\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n```\nkode\n```\n";
    let mut b = open("look", &[("Notat.md", doc)]);
    let omarchy = b.dir.join(".config/omarchy/current/theme");
    std::fs::create_dir_all(&omarchy).unwrap();
    let omarchy = |colors: &str| {
        std::fs::write(omarchy.join("colors.toml"), colors).unwrap();
        crate::theme::reload_omarchy();
    };
    b.update(|s, tx| {
        s.open_file("Notat.md", None, tx);
    });
    for mode in [Mode::Source, Mode::Preview] {
        b.update(|s, _| {
            s.mode = mode;
            s.persist.settings = Default::default();
        });
        b.same_as_a_new_app("at the start");
        let set = |s: &mut App, theme: &str| s.persist.settings.theme = theme.into();
        b.update(|s, _| set(s, "dark"));
        b.same_as_a_new_app("dark");
        b.update(|s, _| s.persist.settings.dark_theme = Some("nord".into()));
        b.same_as_a_new_app("another dark theme");
        b.update(|s, _| s.persist.settings.accent = "#1f8a4c".into());
        b.same_as_a_new_app("another accent");
        b.update(|s, _| set(s, "light"));
        b.same_as_a_new_app("light with the accent");
        b.update(|s, _| s.persist.settings.size += 3);
        b.same_as_a_new_app("another size");
        b.update(|s, _| s.persist.settings.font = "courier".into());
        b.same_as_a_new_app("another font");
        omarchy("background = \"#1a1b26\"\nforeground = \"#c0caf5\"\naccent = \"#7aa2f7\"\n");
        b.update(|s, _| set(s, "system"));
        b.same_as_a_new_app("the theme of Omarchy");
        // The same background, and another colour for the text.
        omarchy("background = \"#1a1b26\"\nforeground = \"#f5c0ca\"\naccent = \"#7aa2f7\"\n");
        b.update(|_, _| {});
        b.same_as_a_new_app("another theme of Omarchy");
        b.update(|s, tx| {
            s.new_note_in(Some(""), Some("Finnes ikke"), tx);
            s.open_file("Notat.md", None, tx);
        });
        b.same_as_a_new_app("a link that has a note now");
        b.update(|s, _| s.delete_path("Finnes ikke.md"));
        b.same_as_a_new_app("a link that lost its note");
    }
    std::fs::remove_dir_all(b.dir.join(".config")).unwrap();
    crate::theme::reload_omarchy();
}

/// The sync status counts the minutes since the last sync, so it asks for a frame each half
/// minute. Work in the window must not add more of them.
#[test]
fn a_window_at_rest_with_sync_on_wakes_each_half_minute() {
    let mut b = open("rest", &[("Notat.md", "# Notat")]);
    b.update(|s, _| {
        s.persist.settings.check_updates = false;
        let sy = &mut s.persist.settings.sync;
        sy.provider = "custom".into();
        sy.when = "manual".into();
        sy.connected = true;
        assert!(s.sync_ready());
    });
    b.rt.poll = Some(|s, t, tx| {
        ran("poll");
        s.poll(t, tx)
    });
    let [work] = b.count(["poll"], |b| {
        for _ in 0..600 {
            b.rt.frame(1.0 / 60.0);
        }
    });
    assert!(work >= 600, "{work} polls in 600 frames");
    let [rest] = b.count(["poll"], |b| {
        b.rt.frame(600.0);
    });
    assert!((10..=45).contains(&rest), "{rest} polls in 10 minutes of rest");
}

#[test]
fn a_scroll_of_the_preview_builds_no_block() {
    let doc: String = (0..200).map(|i| format!("## Del {i}\n\nEt avsnitt med **litt** tekst og [[Lenke {i}]].\n\n- [ ] en oppgave\n\n")).collect();
    let mut b = open("scroll", &[("Lang.md", &doc)]);
    b.update(|s, tx| {
        s.mode = Mode::Preview;
        s.persist.right_open = true;
        s.open_file("Lang.md", None, tx);
    });
    b.settle();
    // The heading that the outline marks, and the last one above the line in the page.
    let marked = |b: &Bench| {
        let e = b.rt.elements();
        let here = e.iter().find(|e| e.key.as_deref() == Some("here")).unwrap();
        let line = b.rect("doc-scroll")[1] + 100.0;
        let above = (0..200).rfind(|i| b.rect(&format!("pv-{}", i * 6))[1] <= line).unwrap_or(0);
        assert!(here.path.contains(&format!("ol-{above}/")), "{} is marked, and the heading at the top is {above}", here.path);
        above
    };
    assert_eq!(marked(&b), 0);
    let [views, blocks] = b.count(["view", "preview_block"], |b| {
        for _ in 0..120 {
            b.rt.wheel(640.0, 400.0, -20.0);
            b.rt.frame(1.0 / 60.0);
        }
        b.settle();
    });
    let top = marked(&b);
    assert!(top > 5, "the scroll passes {top} headings");
    assert_eq!(blocks, 0);
    // The first run finds that the pointer is over the page.
    assert!(views <= top + 4, "{views} runs of the view for {top} headings");

    let [blocks] = b.count(["preview_block"], |b| {
        for _ in 0..100 {
            b.update(|_, _| {});
        }
    });
    assert_eq!(blocks, 0, "100 frames without a change");
    let line = 6 * top + 4;
    let [blocks] = b.count(["preview_block"], |b| b.update(|s, _| s.toggle_task(line)));
    assert!((1..=32).contains(&blocks), "one task builds {blocks} blocks");
    assert!(b.rt.state.active_text().lines().nth(line).unwrap().starts_with("- [x]"));
    let box_ = b.rt.elements().into_iter().find(|e| e.key.as_deref() == Some("box") && e.path.contains(&format!("li-{line}/"))).unwrap();
    assert!(box_.fill.a > 0.0, "the box of the task is full");
}

/// Each edit draws the same page as a new app, in both modes.
#[test]
fn the_page_follows_each_change_of_the_text() {
    let lines = ["# Tittel", "tekst med [[Lenke]]", "", "```", "kode", "> sitat", "- punkt", "1. tall", "- [ ] oppgave", "| a | b |", "| - | - |", "| 1 | 2 |", "---", "![x](finnes ikke.png)", "#merke", "blåbær 🙂"];
    let doc: String = (0..90).map(|i| format!("{}\n", lines[i % lines.len()])).collect();
    let mut b = open("text", &[("Notat.md", &doc), ("Lenke.md", "")]);
    b.update(|s, tx| {
        s.open_file("Notat.md", None, tx);
    });
    let mut n = 7usize;
    for step in 0..10 {
        // Three lines change, come in or go away, at places that differ in each step.
        b.update(|s, _| {
            s.mode = if step % 2 == 0 { Mode::Source } else { Mode::Preview };
            let mut doc: Vec<String> = s.active_text().split('\n').map(String::from).collect();
            for _ in 0..3 {
                n = (n * 1_103_515_245 + 12_345) % 2_147_483_648;
                let (at, new) = (n / 7 % doc.len(), lines[n / 1_000 % lines.len()].to_string());
                match n / 50 % 3 {
                    0 => doc[at] = new,
                    1 => doc.insert(at, new),
                    _ => _ = doc.remove(at),
                }
            }
            s.cur_edit().replace_text(doc.join("\n"));
            s.after_edit();
        });
        b.same_as_a_new_app(&format!("step {step}"));
    }
}
