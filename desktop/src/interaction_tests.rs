//! How the window behaves, driven as a user drives it: presses, keys and window sizes.

use std::path::PathBuf;

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::app::{App, Mode, PalMode, Sec};
use crate::folders::MenuOn;
use crate::store::Session;

/// The locked note from `SYNC.md`. The password `tiger lily` opens it.
const LOCKED: &str = "%QUIRE-LOCKED-NOTE v1 pbkdf2-sha256 1000 MDEyMzQ1Njc4OWFiY2RlZg==

This note is locked with a password. Open it in Quire to read it.

UVVJUkUxuYsECSutmGY8MVrT44GXP+mqVNaRrkyLtnVcXqlJUQ/+AdtwaCyZUuSDFLdqVw==
";

pub(crate) const PLAIN: Mods = Mods { shift: false, ctrl: false, alt: false, logo: false, cmd: false };
pub(crate) const CMD: Mods = Mods { cmd: true, ..PLAIN };
pub(crate) const SHIFT_CMD: Mods = Mods { cmd: true, shift: true, ..PLAIN };

/// A window on a notes folder of its own. It holds the ENV lock and removes the folder at the end.
pub(crate) struct Win {
    pub rt: Runtime<App>,
    pub root: PathBuf,
    dir: PathBuf,
    _env: std::sync::MutexGuard<'static, ()>,
}

impl Drop for Win {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Opens a window of `size` points on a folder with `notes`, in source mode, with no tab open.
pub(crate) fn open(name: &str, size: (f32, f32), notes: &[(&str, &str)]) -> Win {
    let env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("quire-ui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: the ENV lock keeps other tests that read these variables out.
    unsafe {
        std::env::set_var("HOME", &dir);
        std::env::set_var("XDG_CONFIG_HOME", dir.join("cfg"));
        std::env::set_var("XDG_DATA_HOME", dir.join("data"));
    }
    // Not a first start, which writes the sample notes. A test must never look for an update.
    std::fs::create_dir_all(dir.join("cfg/quire")).unwrap();
    std::fs::write(dir.join("cfg/quire/state.json"), r#"{"seeded":true,"settings":{"check_updates":false}}"#).unwrap();
    let root = dir.join("notes");
    std::fs::create_dir_all(&root).unwrap();
    for (rel, text) in notes {
        let file = root.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let mut rt = Runtime::new(crate::app::init(), crate::ui::view, size, Env { system_dark: false, scale: 1.0 });
    rt.on_key = Some(crate::keys::on_key);
    rt.poll = Some(|s, t, tx| s.poll(t, tx));
    let path = root.clone();
    rt.update(|s, tx| {
        s.open_vault(path, tx);
        s.mode = Mode::Source;
    });
    let mut w = Win { rt, root, dir, _env: env };
    w.frames(3);
    w
}

impl Win {
    pub fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.rt.frame(1.0 / 60.0);
        }
    }

    /// Runs `f` on the app as a handler would.
    pub fn act<R>(&mut self, f: impl FnOnce(&mut App, &mut rune::Tx) -> R) -> R {
        let mut out = None;
        self.rt.update(|s, tx| out = Some(f(s, tx)));
        self.frames(2);
        out.unwrap()
    }

    pub fn key(&mut self, key: Key, mods: Mods) {
        self.rt.key(KeyEvent { key, mods });
        self.frames(2);
    }

    pub fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.rt.key(KeyEvent { key: Key::Text(c.to_string()), mods: PLAIN });
        }
        self.frames(2);
    }

    /// Presses the element keyed `key` with the pointer.
    pub fn press(&mut self, key: &str) {
        let (x, y) = self.rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
        self.press_at(x, y);
    }

    pub fn press_at(&mut self, x: f32, y: f32) {
        self.rt.pointer_move(x, y);
        self.rt.pointer_down(x, y);
        self.rt.pointer_up(x, y);
        self.frames(2);
    }

    /// The key of the focused element.
    pub fn focused(&mut self) -> Option<String> {
        self.act(|_, tx| tx.focused().map(str::to_string))
    }

    pub fn text(&mut self) -> String {
        self.act(|s, _| s.active_text().to_string())
    }

    /// Runs a command from the palette, as a user does.
    pub fn command(&mut self, name: &str) {
        self.key(Key::Command('p'), CMD);
        self.typed(name);
        self.key(Key::Enter, PLAIN);
    }

    /// Opens the menu of the note on screen, and starts a rename from it.
    pub fn rename(&mut self) {
        self.press("note-menu");
        self.press("tm-rename");
        assert_eq!(self.focused().as_deref(), Some("rename"));
    }

    /// Presses the element keyed `key` with the right button.
    pub fn secondary(&mut self, key: &str) {
        let (x, y) = self.rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
        self.rt.pointer_move(x, y);
        self.rt.secondary_down(x, y);
        self.rt.secondary_up(x, y);
        self.frames(20);
    }

    /// Where the element keyed `key` is: x, y, width and height.
    pub fn rect(&self, key: &str) -> [f32; 4] {
        self.rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("{key} is there")).rect
    }

    /// Whether the element keyed `key` shows at least a part of itself.
    pub fn shows(&self, key: &str) -> bool {
        self.rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting && e.visible[2] > 1.0 && e.visible[3] > 1.0)
    }
}

/// A note that is open with its password must not lend its text to a note of the same name in
/// the next folder. The next save would write that text over the other note.
#[test]
fn an_unlocked_note_locks_when_another_folder_opens() {
    let mut w = open("switch-unlocked", (1000.0, 700.0), &[("Diary.md", LOCKED)]);
    let second = w.root.with_file_name("second");
    std::fs::create_dir_all(&second).unwrap();
    std::fs::write(second.join("Diary.md"), "# Second diary").unwrap();
    w.act(|s, tx| s.open_file("Diary.md", None, tx));
    w.press("unlock-pass");
    w.typed("tiger lily");
    w.key(Key::Enter, PLAIN);
    assert!(w.text().contains("Blåbær"), "the first folder's note is open");
    // The second folder comes back with the note in a tab, as after an earlier session.
    let to = second.clone();
    w.act(move |s, tx| {
        let ses = Session { tabs: vec!["Diary.md".into()], active: Some("Diary.md".into()), ..Default::default() };
        s.persist.sessions.insert(to.to_string_lossy().into_owned(), ses);
        s.open_vault(to, tx);
    });
    assert_eq!(w.text(), "# Second diary");
    w.typed("x");
    w.act(|s, _| {
        s.flush_notes();
        s.writer.wait(std::time::Duration::from_secs(5));
        assert!(s.unlocked.is_empty(), "the first folder's plain text left memory");
    });
    assert_eq!(std::fs::read_to_string(second.join("Diary.md")).unwrap(), "x# Second diary");
}

/// A folder that opens reads its notes from disk. The words of the last half second must be
/// there first, also when it is the folder that is open already.
#[test]
fn a_folder_opens_with_the_words_typed_just_before() {
    let mut w = open("open-again", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.typed("new ");
    let root = w.root.clone();
    w.act(move |s, tx| s.open_vault(root, tx));
    assert_eq!(w.text(), "new words");
}

#[test]
fn restoring_the_sample_notes_saves_the_open_note_first() {
    let mut w = open("restore", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.typed("new ");
    w.act(|s, tx| {
        s.reset_sample(tx);
        s.writer.wait(std::time::Duration::from_secs(5));
    });
    assert_eq!(std::fs::read_to_string(w.root.join("Plan.md")).unwrap(), "new words");
}

/// The text that the editor has selected.
fn selected(w: &mut Win) -> String {
    w.act(|s, _| {
        let e = s.cur_edit();
        e.text[e.anchor.min(e.focus)..e.anchor.max(e.focus)].to_string()
    })
}

/// A few letters have another byte length in lower case: `ẞ`, `İ`, and the signs for kelvin and
/// ångström. A match beside one of them must not cut a letter, which stops the app.
#[test]
fn search_finds_text_beside_letters_that_change_length_in_lower_case() {
    let cases = [
        ("a", "åå 5 \u{212b}ngstrøm a", "a"),
        ("elvin", "å 300 \u{212a}elvin", "elvin"),
        ("\u{1e9e}", "Die Straße ßå", "ß"),
        ("stanbul", "aå\u{130}stanbul", "stanbul"),
        ("å", "\u{1e9e}\u{23a} Blåbær", "å"),
        ("\u{212a}", "kø", "k"),
        ("BLÅBÆR", "Tre blåbær", "blåbær"),
    ];
    for (query, note, want) in cases {
        let mut w = open("search-case", (1000.0, 700.0), &[("Note.md", note)]);
        w.act(|s, tx| s.open_search(tx));
        w.typed(query);
        w.press("hit-0");
        assert_eq!(selected(&mut w), want, "{query} in {note}");
    }
}

/// Focus mode hides the sidebar and the note's name. A command that asks for a name there leaves
/// focus mode, so the typed name goes into its field and not into the note.
#[test]
fn a_name_typed_from_focus_mode_goes_into_its_field() {
    for (command, field) in [("New folder", "new-folder"), ("Rename note", "rename")] {
        let mut w = open("focus-name", (1000.0, 700.0), &[("Plan.md", "words")]);
        w.act(|s, tx| s.open_file("Plan.md", None, tx));
        w.key(Key::Command('.'), CMD);
        assert!(w.act(|s, _| s.focus));
        w.command(command);
        assert!(w.shows(field), "{command}");
        assert_eq!(w.focused().as_deref(), Some(field));
        w.typed("x");
        assert_eq!(w.text(), "words", "{command}");
    }
}

/// A narrow window has no sidebar beside the note, so the search opens over the note. What the
/// user types after the shortcut must not change the note.
#[test]
fn words_typed_for_the_search_never_go_into_the_note() {
    let mut w = open("narrow-search", (640.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    assert_eq!(w.focused().as_deref(), Some("editor"));
    w.key(Key::Command('f'), SHIFT_CMD);
    w.typed("find me");
    assert!(w.shows("drawer"));
    assert_eq!((w.act(|s, _| s.query.text.clone()).as_str(), w.text().as_str()), ("find me", "words"));
    w.key(Key::Escape, PLAIN);
    assert!(!w.act(|s, _| s.drawer));
    assert_eq!(w.focused().as_deref(), Some("editor"));
    // In a wide window the field takes the words too, also when another field was open before.
    w.rt.set_viewport((1000.0, 700.0), 1.0);
    let before: [fn(&mut App, &mut rune::Tx); 3] = [|_, _| {}, |s, tx| s.open_palette(PalMode::Files, tx), |s, tx| s.start_rename(tx)];
    for open_field in before {
        w.act(|s, tx| {
            s.query = Default::default();
            s.focus_editor(tx);
        });
        w.act(open_field);
        w.key(Key::Command('f'), SHIFT_CMD);
        w.typed("find me");
        assert_eq!(w.act(|s, _| (s.query.text.clone(), s.palette.is_some())), ("find me".into(), false));
        assert_eq!(w.text(), "words");
    }
}

type Open = fn(&mut App, &mut rune::Tx);

/// The states where something else than the note takes the keys.
const OVER_THE_NOTE: [(&str, Open); 9] = [
    ("settings", |s, _| s.open_settings()),
    ("palette", |s, tx| s.open_palette(PalMode::Files, tx)),
    ("password dialog", |s, tx| s.ask_lock(tx)),
    ("tree menu", |s, _| s.open_tree_menu(MenuOn::Root, 60.0, 300.0)),
    ("folder menu", |s, _| s.vault_menu = true),
    ("format menu", |s, _| s.fmt_menu = true),
    ("name of the note", |s, tx| s.start_rename(tx)),
    ("name of a folder", |s, tx| s.start_new_folder("", tx)),
    ("search", |s, tx| s.open_search(tx)),
];

#[test]
fn format_shortcuts_change_the_note_only_while_it_takes_the_keys() {
    let keys = [(Key::Command('b'), CMD), (Key::Command('i'), CMD), (Key::Command('k'), CMD), (Key::Command('i'), SHIFT_CMD)];
    let mut w = open("format-keys", (1000.0, 700.0), &[("Plan.md", "words")]);
    for (name, over) in OVER_THE_NOTE {
        for (key, mods) in keys.clone() {
            w.act(|s, tx| s.open_vault(s.vault.as_ref().unwrap().path.clone(), tx));
            w.act(|s, tx| s.open_file("Plan.md", None, tx));
            w.key(Key::Command('a'), CMD);
            w.act(over);
            w.key(key.clone(), mods);
            assert_eq!(w.text(), "words", "{key:?} over the note: {name}");
            assert!(w.rt.file_dialog().is_none(), "{key:?} over the note: {name}");
        }
    }
    // In the note they work. No shortcut has Alt.
    w.act(|s, tx| s.open_vault(s.vault.as_ref().unwrap().path.clone(), tx));
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.key(Key::Command('a'), CMD);
    w.key(Key::Command('b'), Mods { alt: true, ..CMD });
    assert_eq!(w.text(), "words");
    w.key(Key::Command('b'), CMD);
    assert_eq!(w.text(), "**words**");
}

/// The password dialog locks the note that it opened on, so no shortcut may change the note
/// under it.
#[test]
fn shortcuts_wait_until_the_password_dialog_closes() {
    let mut w = open("dialog-keys", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.act(|s, tx| s.ask_lock(tx));
    let keys = [('n', CMD), ('o', CMD), ('p', CMD), ('e', CMD), (',', CMD), ('.', CMD), ('\\', CMD), ('f', SHIFT_CMD)];
    for (c, mods) in keys {
        w.key(Key::Command(c), mods);
        let still = w.act(|s, _| {
            s.lock_dialog.is_some() && s.active.as_deref() == Some("Plan.md") && s.palette.is_none() && !s.settings_open && !s.focus && s.mode == Mode::Source && s.persist.left_open
        });
        assert!(still, "{c}");
    }
    w.key(Key::Escape, PLAIN);
    w.key(Key::Command('n'), CMD);
    assert_eq!(w.act(|s, _| s.active.clone()).as_deref(), Some("Untitled.md"));
}

#[test]
fn a_shortcut_closes_an_open_menu() {
    let mut w = open("menu-keys", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    for (name, menu) in &OVER_THE_NOTE[3..6] {
        for (c, mods) in [('o', CMD), ('p', CMD), (',', CMD), ('f', SHIFT_CMD), ('e', CMD), ('\\', CMD)] {
            w.act(menu);
            w.key(Key::Command(c), mods);
            assert!(w.act(|s, _| s.tree_menu.is_none() && !s.vault_menu && !s.fmt_menu), "{c} with the {name} open");
            w.act(|s, _| {
                (s.palette, s.settings_open, s.mode, s.persist.left_open) = (None, false, Mode::Source, true);
            });
        }
    }
}

/// The README says that these shortcuts do the same as the toolbar buttons, and those take the
/// marks away again.
#[test]
fn bold_and_italic_shortcuts_take_the_marks_away_again() {
    let mut w = open("toggle-marks", (1000.0, 700.0), &[("Plan.md", "blåbær")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    for (c, button, marked) in [('b', "fmt-bold", "**blåbær**"), ('i', "fmt-italic", "*blåbær*")] {
        w.key(Key::Command('a'), CMD);
        w.key(Key::Command(c), CMD);
        assert_eq!(w.text(), marked);
        w.key(Key::Command(c), CMD);
        assert_eq!(w.text(), "blåbær", "a second press of {c}");
        w.press(button);
        assert_eq!(w.text(), marked, "the button and the shortcut agree");
        w.key(Key::Command(c), CMD);
        assert_eq!(w.text(), "blåbær");
    }
}

#[test]
fn tab_indents_the_selected_lines_and_keeps_their_text() {
    let mut w = open("tab", (1000.0, 700.0), &[("Plan.md", "- blå\n\n- bær 🫐\n- end")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    // From the middle of the first line to the end of the third.
    w.act(|s, _| s.cur_edit().set_selection(2, 19));
    assert_eq!(selected(&mut w), "blå\n\n- bær 🫐");
    w.key(Key::Tab, PLAIN);
    assert_eq!(w.text(), "  - blå\n\n  - bær 🫐\n- end");
    assert_eq!(selected(&mut w), "blå\n\n  - bær 🫐", "the same text stays selected");
    w.key(Key::Command('z'), CMD);
    assert_eq!(w.text(), "- blå\n\n- bær 🫐\n- end", "one undo step");
    // A selection of whole lines ends at the start of the next line, which stays as it is.
    w.act(|s, _| s.cur_edit().set_selection(7, 0));
    w.key(Key::Tab, PLAIN);
    assert_eq!(w.text(), "  - blå\n\n- bær 🫐\n- end");
    // With no selection, Tab puts two spaces at the caret.
    w.act(|s, _| s.cur_edit().set_selection(0, 0));
    w.key(Key::Tab, PLAIN);
    assert_eq!(w.text(), "    - blå\n\n- bær 🫐\n- end");
}

/// The active note, and every note of the folder.
fn notes(w: &mut Win) -> (String, Vec<String>) {
    w.act(|s, _| (s.active.clone().unwrap_or_default(), s.files().keys().cloned().collect()))
}

/// The name field keeps the typed name when it loses the focus, as in the design.
#[test]
fn a_press_beside_the_name_field_renames_the_note() {
    let texts = [("Other.md", "See [[Plan]]"), ("Plan.md", "words")];
    for (on, focus, active) in [("editor", "editor", "Møte.md"), ("file:Other.md", "editor", "Other.md"), ("panel-search", "search", "Møte.md")] {
        let mut w = open("rename-blur", (1000.0, 700.0), &texts);
        w.act(|s, tx| s.open_file("Plan.md", None, tx));
        w.rename();
        w.typed("Møte");
        w.press(on);
        assert_eq!(notes(&mut w), (active.into(), vec!["Møte.md".into(), "Other.md".into()]), "a press on {on}");
        assert!(w.act(|s, _| s.renaming.is_none()), "a press on {on} closes the field");
        assert_eq!(w.focused().as_deref(), Some(focus), "a press on {on}");
        assert_eq!(w.act(|s, _| s.files()["Other.md"].clone()), "See [[Møte]]");
    }
}

#[test]
fn escape_and_an_empty_name_leave_the_name_as_it_is() {
    let mut w = open("rename-none", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    for (typed, end) in [("Møte", Key::Escape), ("", Key::Enter), ("Plan", Key::Enter), ("  ", Key::Enter)] {
        w.rename();
        w.key(Key::Backspace, PLAIN);
        w.typed(typed);
        w.key(end, PLAIN);
        assert_eq!(notes(&mut w).1, ["Plan.md"], "{typed}");
        assert!(w.act(|s, _| s.renaming.is_none() && s.notice.is_none()), "{typed}");
        assert_eq!(w.focused().as_deref(), Some("editor"));
    }
}

/// A rename that cannot be done says why. It never writes over a file, also not over one that
/// Quire does not show because its text is not UTF-8.
#[test]
fn a_name_that_cannot_be_used_gives_a_notice() {
    let mut w = open("rename-taken", (1000.0, 700.0), &[("Sub/Plan.md", "words"), ("Sub/Other.md", "other")]);
    std::fs::write(w.root.join("Sub/Latin.md"), b"bl\xe5b\xe6r").unwrap();
    w.act(|s, tx| s.open_file("Sub/Plan.md", None, tx));
    for (name, says) in [
        ("Other", "Sub already has a note named Other."),
        ("Latin", "Sub already has a file named Latin.md."),
        (".hidden", "Quire hides notes that start with a dot. Pick another name."),
    ] {
        w.rename();
        w.typed(name);
        w.key(Key::Enter, PLAIN);
        assert_eq!(notes(&mut w), ("Sub/Plan.md".into(), vec!["Sub/Other.md".into(), "Sub/Plan.md".into()]));
        assert_eq!(w.act(|s, _| s.notice.take()).as_deref(), Some(says));
    }
    // The same name for a new note, from the quick switcher.
    for name in [".hidden", "Sub/.hidden", ".Sub/Plan"] {
        w.key(Key::Command('o'), CMD);
        w.typed(name);
        w.key(Key::Enter, PLAIN);
        assert_eq!(notes(&mut w).1.len(), 2, "{name}");
        assert_eq!(w.act(|s, _| s.notice.take()).as_deref(), Some("Quire hides notes that start with a dot. Pick another name."));
    }
    w.act(|s, _| s.writer.wait(std::time::Duration::from_secs(5)));
    assert_eq!(std::fs::read(w.root.join("Sub/Latin.md")).unwrap(), b"bl\xe5b\xe6r");
}

#[test]
fn the_window_closes_with_the_typed_name() {
    let mut w = open("rename-close", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.rename();
    w.typed("Møte");
    w.act(|s, _| s.flush_all());
    assert_eq!(std::fs::read_to_string(w.root.join("Møte.md")).unwrap(), "words");
    assert!(!w.root.join("Plan.md").exists());
}

/// A press beside the open folder menu closes it and does nothing else, as in the design.
#[test]
fn a_press_beside_the_folder_menu_only_closes_it() {
    let mut w = open("folder-menu", (1280.0, 800.0), &[("Plan.md", "# One\n\nwords\n\n## Two"), ("Other.md", "other")]);
    w.act(|s, tx| s.open_file("Other.md", None, tx));
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.act(|s, _| s.cur_edit().set_selection(3, 3));
    w.act(|s, _| s.persist.right_open = true);
    w.frames(30);
    for on in ["editor", "file:Other.md", "tab:Other.md", "mode", "fmt-bold", "outline"] {
        let [x, y, width, height] = w.rect(on);
        w.press("vault-button");
        assert!(w.shows("vault-menu"));
        // The menu can cover the middle of a tree row, so go to the right end of it.
        w.press_at(if on.starts_with("file:") { x + width - 3.0 } else { x + width / 2.0 }, y + height / 2.0);
        assert!(w.act(|s, _| !s.vault_menu), "a press on {on} closes the menu");
        let same = w.act(|s, _| s.active.as_deref() == Some("Plan.md") && s.mode == Mode::Source && s.cur_edit().focus == 3);
        assert!(same, "a press on {on} does nothing else");
        assert_eq!(w.text(), "# One\n\nwords\n\n## Two", "{on}");
        assert_eq!(w.focused().as_deref(), Some("editor"), "the note takes the keys again after a press on {on}");
    }
    // Escape closes it too, and the next words go into the note.
    w.press("vault-button");
    w.key(Key::Escape, PLAIN);
    assert!(!w.shows("vault-menu"));
    w.typed("x");
    assert_eq!(w.text(), "# Oxne\n\nwords\n\n## Two");
}

impl Win {
    /// Opens the folder again with these notes in tabs, as after a restart. The last one shows.
    pub fn restart_with_tabs(&mut self, tabs: &[&str]) {
        let tabs: Vec<String> = tabs.iter().map(|t| t.to_string()).collect();
        self.act(|s, tx| {
            let root = s.vault.as_ref().unwrap().path.clone();
            s.vault = None;
            let ses = Session { active: tabs.last().cloned(), tabs, ..Default::default() };
            s.persist.sessions.insert(root.to_string_lossy().into_owned(), ses);
            s.open_vault(root, tx);
        });
    }

    /// Turns the wheel over the note until the note rests.
    pub fn scroll(&mut self, dy: f32) {
        self.rt.pointer_move(600.0, 400.0);
        self.rt.wheel(600.0, 400.0, dy);
        self.frames(40);
    }

    /// What the text field keyed `key` holds.
    pub fn field_text(&self, key: &str) -> Option<String> {
        self.rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.text)
    }
}

/// The next tab can hold a note that this window has not shown before. The first words and the
/// first press must land in it as in any open note, and it starts at its top.
#[test]
fn the_next_note_is_ready_when_a_tab_closes() {
    let long: String = (1..=80).map(|i| format!("line {i}\n\n")).collect();
    for close in ["x", "middle", "command", "delete", "delete-folder", "outside"] {
        let c = if close == "delete-folder" { "Sub/C.md" } else { "C.md" };
        let mut w = open("next-tab", (1000.0, 700.0), &[("A.md", &long), ("B.md", &long), (c, &long)]);
        w.restart_with_tabs(&["A.md", "B.md", c]);
        w.scroll(-900.0);
        assert!(!w.shows("ln-0"), "the note is scrolled");
        match close {
            "x" => {
                let (x, y) = w.rt.find("tab:C.md/x").unwrap();
                w.rt.pointer_move(x, y);
                w.rt.pointer_down(x, y);
                w.rt.pointer_up(x, y);
            }
            "middle" => {
                let (x, y) = w.rt.find("tab:C.md").unwrap();
                w.rt.button_down(x, y, rune::PointerButton::Middle);
                w.rt.button_up(x, y, rune::PointerButton::Middle);
            }
            "command" => {
                w.key(Key::Command('p'), CMD);
                w.typed("Close tab");
                w.rt.key(KeyEvent { key: Key::Enter, mods: PLAIN });
            }
            "delete" => {
                let (x, y) = w.rt.find("file:C.md").unwrap();
                w.rt.secondary_down(x, y);
                w.rt.secondary_up(x, y);
                w.frames(2);
                let (x, y) = w.rt.find("tm-trash").unwrap();
                w.rt.pointer_move(x, y);
                w.rt.pointer_down(x, y);
                w.rt.pointer_up(x, y);
            }
            "delete-folder" => {
                w.act(|s, _| s.ask_delete_folder("Sub", 100.0, 300.0));
                let (x, y) = w.rt.find("tm-delete").unwrap();
                w.rt.pointer_move(x, y);
                w.rt.pointer_down(x, y);
                w.rt.pointer_up(x, y);
            }
            // A sync or another app took the note away.
            _ => w.rt.update(|s, _| s.close_tab("C.md")),
        }
        w.frames(1);
        assert!(w.shows("ln-0"), "{close}: the next note shows its top in the first frame");
        assert_eq!(notes(&mut w).0, "B.md", "{close}");
        assert_eq!(w.field_text("editor").as_deref(), Some(long.as_str()), "{close}");
        if close != "outside" {
            assert_eq!(w.focused().as_deref(), Some("editor"), "{close}");
            w.typed("x");
            assert!(w.text().starts_with("xline 1"), "{close}");
        }
        // A tab that is not on screen goes, and the note on screen stays where it is.
        w.scroll(-900.0);
        w.act(|s, _| s.delete_path("A.md"));
        assert!(!w.shows("ln-0"), "{close}");
    }
}

/// A press on another tab ends a rename, and the note keeps the typed name.
#[test]
fn a_press_on_a_tab_keeps_a_typed_name() {
    let texts = [("Other.md", "other"), ("Plan.md", "words")];
    for (on, after, tabs) in [("tab:Other.md", "Other.md", vec!["Other.md", "Møte.md"]), ("tab:Other.md/x", "Møte.md", vec!["Møte.md"])] {
        let mut w = open("tab-rename", (1000.0, 700.0), &texts);
        w.act(|s, tx| s.open_file("Other.md", None, tx));
        w.act(|s, tx| s.open_file("Plan.md", None, tx));
        w.frames(60);
        w.rename();
        w.typed("Møte");
        w.press(on);
        assert_eq!(notes(&mut w), (after.into(), vec!["Møte.md".into(), "Other.md".into()]), "a press on {on}");
        assert_eq!(w.act(|s, _| s.tabs.clone()), tabs, "a press on {on}");
        assert_eq!(w.focused().as_deref(), Some("editor"), "a press on {on}");
    }
}

/// The sections of the settings share one scroll area. A long section leaves it scrolled.
#[test]
fn every_section_of_the_settings_opens_at_its_top() {
    let mut w = open("sections", (900.0, 420.0), &[("A.md", "a")]);
    w.act(|s, _| {
        s.settings_mut().mcp.enabled = true;
        s.settings_open = true;
        s.set_sec = Sec::Mcp;
    });
    w.frames(30);
    let scrolled = |w: &Win, title: &str| {
        let y = |key: &str| w.rt.presented(key).unwrap_or_else(|| panic!("{key} is on screen")).0[1];
        y("set-scroll") - y(&format!("set-body-{title}"))
    };
    let top = scrolled(&w, "MCP");
    assert!(top.abs() < 8.0, "{top}");
    let (x, y) = w.rt.find("set-scroll").unwrap();
    w.rt.wheel(x, y, -500.0);
    w.frames(60);
    assert!(scrolled(&w, "MCP") > 100.0, "the wheel scrolls {}", scrolled(&w, "MCP"));
    w.press("nav-Shortcuts");
    w.frames(30);
    assert_eq!(scrolled(&w, "Shortcuts"), top, "the section Shortcuts starts at its top");
}

/// Escape closes what is open. With nothing open the note keeps the keys, and a search that
/// closes gives them back to the note.
#[test]
fn escape_closes_the_search_and_keeps_the_keys_in_the_note() {
    let mut w = open("escape", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.key(Key::Escape, PLAIN);
    w.typed("a");
    assert_eq!(w.text(), "awords");
    w.key(Key::Command('f'), SHIFT_CMD);
    w.typed("wo");
    assert!(w.shows("search") && !w.shows("vault-button"));
    w.key(Key::Escape, PLAIN);
    assert!(w.shows("vault-button") && !w.shows("search"), "the folder name is back");
    w.typed("r");
    assert_eq!((w.act(|s, _| s.query.text.clone()).as_str(), w.text().as_str()), ("wo", "arwords"));
    // The next search starts with the words of the last one selected.
    w.key(Key::Command('f'), SHIFT_CMD);
    w.typed("ar");
    assert_eq!(w.act(|s, _| s.query.text.clone()), "ar");
    w.press("search-close");
    assert_eq!(w.focused().as_deref(), Some("editor"));
}

/// The note takes the keys again when the field for a new folder closes.
#[test]
fn the_note_takes_the_keys_after_a_new_folder() {
    let mut w = open("new-folder-keys", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    for (name, end, says) in [
        ("Idéer", Key::Escape, None),
        ("Idéer", Key::Enter, None),
        ("Idéer", Key::Enter, Some("A folder named Idéer is already there.")),
        (".hidden", Key::Enter, Some("Quire hides folders that start with a dot. Pick another name.")),
        ("", Key::Enter, None),
    ] {
        w.press("vault-button");
        w.press("menu-folder");
        w.typed(name);
        w.key(end, PLAIN);
        assert!(!w.shows("new-folder"), "{name}");
        assert_eq!(w.act(|s, _| s.notice.take()).as_deref(), says, "{name}");
        assert_eq!(w.focused().as_deref(), Some("editor"), "{name}");
    }
    assert_eq!(w.act(|s, _| s.vault.as_ref().unwrap().folders.clone()), ["Idéer"]);
}

/// A press on a button beside the note leaves the keys in the note. The next words are not lost.
#[test]
fn a_press_beside_the_note_leaves_the_keys_in_the_note() {
    let mut w = open("keep-keys", (1280.0, 800.0), &[("Plan.md", &"words #tag\n".repeat(200)), ("Sub/Deep.md", "x")]);
    w.act(|s, tx| {
        s.open_file("Plan.md", None, tx);
        s.toggle_pin("Plan.md");
        s.persist.right_open = true;
    });
    for on in ["toggle-left", "toggle-left", "dir:Sub", "vault-button", "panel-search", "note-menu", "fmt-more", "fmt-bold", "words", "outline", "pins-head"] {
        w.frames(60);
        w.press(on);
        w.key(Key::Escape, PLAIN);
        w.frames(20);
        assert_eq!(w.focused().as_deref(), Some("editor"), "a press on {on}");
    }
    // A press on the scroll bar scrolls the note and leaves the keys in it.
    // The bar shows one frame after the pointer comes over the note.
    let (x, y) = (1280.0 - 236.0 - 5.0, 600.0);
    w.rt.pointer_move(x, y);
    w.frames(1);
    w.press_at(x, y);
    w.frames(20);
    assert_eq!(w.focused().as_deref(), Some("editor"), "a press on the scroll bar");
    assert!(w.rt.elements().iter().any(|e| e.key.as_deref() == Some("editor") && e.rect[1] < 0.0), "the press scrolls");
    // A press on a field still moves the keys to it.
    w.press("panel-search");
    assert_eq!(w.focused().as_deref(), Some("search"));
    // The middle of the note is above the window now, so the press goes to a line on screen.
    w.press_at(640.0, 300.0);
    assert_eq!(w.focused().as_deref(), Some("editor"));
    w.press("search");
    assert_eq!(w.focused().as_deref(), Some("search"));
}

/// With more tabs than fit, the tab of the note on screen stays in sight, and so does the
/// button for a new note.
#[test]
fn many_tabs_stay_in_reach() {
    let names: Vec<String> = (1..=40).map(|i| format!("Note {i:02}.md")).collect();
    let texts: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "words")).collect();
    let tabs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut w = open("many-tabs", (900.0, 600.0), &texts);
    let in_sight = |w: &mut Win, key: &str| {
        w.rt.settle_all();
        w.frames(60);
        let e = w.rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
        assert!(e.visible[2] >= e.rect[2] - 0.5, "{key}: {:?}, visible {:?}", e.rect, e.visible);
        e.rect
    };
    // After a restart the last tab holds the note on screen.
    w.restart_with_tabs(&tabs);
    in_sight(&mut w, "tab:Note 40.md");
    in_sight(&mut w, "new-tab");
    for width in [520.0, 680.0, 1280.0, 1600.0] {
        w.rt.set_viewport((width, 600.0), 1.0);
        for name in ["Note 01.md", "Note 20.md", "Note 40.md"] {
            w.act(move |s, tx| s.open_file(name, None, tx));
            in_sight(&mut w, &format!("tab:{name}"));
            in_sight(&mut w, "new-tab");
        }
    }
    // Few tabs show their whole names, the first one over the text, and the button stands right
    // after the last one.
    w.restart_with_tabs(&tabs[..3]);
    let tab = in_sight(&mut w, "tab:Note 03.md");
    assert_eq!(in_sight(&mut w, "new-tab")[0], tab[0] + tab[2]);
    let (first, text) = (in_sight(&mut w, "tab:Note 01.md"), w.rect("ln-0"));
    assert!((first[0] + 10.0 - text[0]).abs() < 1.0, "the first name starts at {} and the text at {}", first[0] + 10.0, text[0]);
}

/// Forty notes, with the palette open on them.
fn palette_on_forty(name: &str, size: (f32, f32)) -> Win {
    let names: Vec<String> = (1..=40).map(|i| format!("Note {i:02}.md")).collect();
    let texts: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "words")).collect();
    let mut w = open(name, size, &texts);
    // The pointer rests where the list opens.
    w.rt.pointer_move(size.0 / 2.0, size.1 / 2.0);
    w.frames(2);
    w.key(Key::Command('o'), CMD);
    w.frames(30);
    w
}

/// The selected row of the palette.
fn pal_idx(w: &Win) -> usize {
    w.rt.state.palette.as_ref().expect("the palette is open").idx
}

/// The pointer selects a row of the palette when it moves. While it rests, the first row stays
/// selected and the arrow keys go through the whole list.
#[test]
fn a_pointer_at_rest_leaves_the_palette_to_the_keys() {
    let mut w = palette_on_forty("palette-pointer", (1000.0, 700.0));
    assert_eq!(pal_idx(&w), 0, "Enter opens the first note");
    for i in 1..=20 {
        w.key(Key::Down, PLAIN);
        w.frames(20);
        assert_eq!(pal_idx(&w), i);
    }
    w.rt.pointer_move(500.0, 340.0);
    w.frames(2);
    let row = format!("pal-{}", pal_idx(&w));
    let r = w.rt.elements().into_iter().find(|e| e.key.as_deref() == Some(&row)).unwrap().rect;
    assert!(r[1] <= 340.0 && 340.0 <= r[1] + r[3], "the row under the pointer is selected: {r:?}");
}

/// A typed letter selects the first match, and the list shows it.
#[test]
fn a_typed_letter_shows_the_first_match() {
    let mut w = palette_on_forty("palette-top", (1000.0, 700.0));
    for (key, text) in [(None, "n"), (Some(Key::Backspace), "")] {
        for _ in 0..30 {
            w.key(Key::Down, PLAIN);
        }
        w.frames(40);
        assert!(!w.shows("pal-0"), "the list is scrolled");
        match key {
            None => w.typed(text),
            Some(k) => w.key(k, PLAIN),
        }
        w.frames(2);
        assert_eq!(pal_idx(&w), 0);
        assert!(w.shows("pal-0"));
    }
}

/// A locked note takes the keys in its password field when it opens. A password that was typed
/// for one note, and its error, never show for another one.
#[test]
fn a_locked_note_asks_for_its_own_password() {
    let mut w = open("lock-field", (1000.0, 700.0), &[("Diary.md", LOCKED), ("Plan.md", "words"), ("Second.md", LOCKED)]);
    for mode in [Mode::Source, Mode::Preview] {
        w.act(|s, tx| {
            s.mode = mode;
            s.open_file("Plan.md", None, tx);
        });
        w.key(Key::Command('o'), CMD);
        w.typed("Diary");
        w.key(Key::Enter, PLAIN);
        w.typed("wrong");
        w.key(Key::Enter, PLAIN);
        assert!(w.act(|s, _| s.unlock_error.is_some()));
        assert_eq!(w.focused().as_deref(), Some("unlock-pass"), "try again at once");
        w.press("file:Second.md");
        assert_eq!(w.act(|s, _| (s.unlock_error.clone(), s.fields["unlock-pass"].text.clone())), (None, String::new()));
        w.frames(60);
        w.press("tab:Second.md/x");
        assert_eq!(notes(&mut w).0, "Diary.md");
        w.typed("tiger lily");
        w.key(Key::Enter, PLAIN);
        assert!(w.act(|s, _| s.note_unlocked("Diary.md")));
        w.act(|s, _| s.relock());
    }
}

/// Cancel and Escape leave no password in memory, and the note takes the keys again.
#[test]
fn a_cancelled_lock_leaves_no_password() {
    let mut w = open("lock-cancel", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    for escape in [true, false] {
        w.press("note-menu");
        w.press("tm-lock");
        assert_eq!(w.focused().as_deref(), Some("lock-pass"));
        w.typed("tiger lily");
        w.key(Key::Tab, PLAIN);
        w.typed("tiger");
        w.key(Key::Enter, PLAIN);
        assert_eq!(w.act(|s, _| s.lock_dialog.clone()).as_deref(), Some("The two passwords are not the same."));
        if escape {
            w.key(Key::Escape, PLAIN);
        } else {
            w.press("lock-cancel");
        }
        assert!(w.act(|s, _| s.lock_dialog.is_none() && s.fields.is_empty()));
        assert_eq!(w.focused().as_deref(), Some("editor"));
        assert!(!w.act(|s, _| s.note_unlocked("Plan.md")));
    }
}

/// The box that asks before a folder goes to the trash ends inside the window, also with a long
/// folder name near the bottom edge.
#[test]
fn the_question_about_a_folder_stays_in_the_window() {
    let long = "Et veldig langt mappenavn som fortsetter og fortsetter til det ikke lenger er plass på linjen";
    let mut w = open("confirm-long", (700.0, 400.0), &[("Kort/A.md", "x"), (&format!("{long}/A.md"), "x")]);
    for folder in ["Kort", long] {
        w.act(|s, _| s.ask_delete_folder(folder, 200.0, 390.0));
        w.frames(30);
        let r = w.rt.elements().into_iter().find(|e| e.key.as_deref() == Some("tree-menu")).unwrap().rect;
        assert!(r[1] >= 0.0 && r[1] + r[3] <= 400.0, "{folder}: {r:?}");
        w.key(Key::Escape, PLAIN);
        w.frames(30);
    }
}

/// A right click in the tree opens the menu for what is under the pointer: a note, a folder, or
/// the folder root in the empty space. Each menu is inside the window.
#[test]
fn a_right_click_in_the_tree_opens_the_menu_for_that_place() {
    let names: Vec<String> = (1..=30).map(|i| format!("Note {i:02}.md")).collect();
    let mut many: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "words")).collect();
    many.push(("Sub/Deep.md", "x"));
    for (size, texts) in [((800.0, 400.0), &many[..]), ((1000.0, 700.0), &many[29..])] {
        let mut w = open("tree-menus", size, texts);
        let empty = (120.0, size.1 - 110.0);
        let last = format!("file:Note {:02}.md", if size.1 < 500.0 { 5 } else { 30 });
        for (at, on) in [(w.rt.find(&last), "note"), (w.rt.find("dir:Sub"), "folder"), ((size.1 > 500.0).then_some(empty), "root")] {
            let Some((x, y)) = at else { continue };
            w.rt.pointer_move(x, y);
            w.rt.secondary_down(x, y);
            w.rt.secondary_up(x, y);
            w.frames(30);
            let got = w.act(|s, _| match s.tree_menu.as_ref().map(|m| &m.on) {
                Some(MenuOn::Note(_)) => "note",
                Some(MenuOn::Folder(_)) => "folder",
                Some(MenuOn::Root) => "root",
                _ => "none",
            });
            assert_eq!(got, on, "{size:?}");
            let r = w.rt.elements().into_iter().find(|e| e.key.as_deref() == Some("tree-menu")).unwrap().rect;
            assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= size.0 && r[1] + r[3] <= size.1, "{on} {size:?}: {r:?}");
            w.key(Key::Escape, PLAIN);
            w.frames(30);
        }
    }
}

/// The status bar counts one word, not "1 words", also for a selection.
#[test]
fn the_status_bar_counts_one_word() {
    let mut w = open("one-word", (1000.0, 700.0), &[("Tom.md", ""), ("Ett.md", "blåbær"), ("To.md", "blåbær fløte")]);
    for (note, sel, says) in [("Tom.md", 0, "0 words"), ("Ett.md", 0, "1 word"), ("Ett.md", 8, "1 of 1 word"), ("To.md", 8, "1 of 2 words")] {
        w.act(move |s, tx| {
            s.open_file(note, None, tx);
            s.cur_edit().set_selection(0, sel);
        });
        assert!(w.rt.elements().iter().any(|e| e.text.as_deref() == Some(says)), "{note}: {says}");
    }
}

/// In focus mode the row of the caret stays near the middle of the window, also in a paragraph
/// that is higher than the window.
#[test]
fn typewriter_scrolling_follows_the_caret_in_a_long_paragraph() {
    let long = "blåbær og fløte ".repeat(260);
    let text = format!("start\n\n{long}\n\nend\n");
    let mut w = open("typewriter", (1000.0, 700.0), &[("Plan.md", &text)]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.key(Key::Command('.'), CMD);
    w.frames(60);
    let caret = |w: &Win| w.rt.elements().into_iter().find(|e| e.key.as_deref() == Some("editor")).and_then(|e| e.caret).expect("the note has the keys");
    // The place counts from the top of the note, which is under the title bar.
    let place = w.rt.elements().iter().find(|e| e.key.as_deref() == Some("doc-scroll")).unwrap().rect[1] + 700.0 * 0.42;
    let middle = "start\n\n".len() + "blåbær og fløte ".len() * 130;
    let end = "start\n\n".len() + long.len();
    for (what, at) in [("middle", middle), ("end", end), ("empty line", end + 1)] {
        w.act(move |s, _| s.cur_edit().set_selection(at, at));
        for typed in ["ø", " ", "x"] {
            w.typed(typed);
            w.frames(20);
            let [_, y, _, h] = caret(&w);
            assert!((y + h / 2.0 - place).abs() < h, "the caret is at {y} after {typed:?} at the {what}");
        }
    }
    // Enter moves the caret to a line with no letter.
    w.key(Key::Enter, PLAIN);
    w.frames(20);
    let [_, y, _, h] = caret(&w);
    assert!((y + h / 2.0 - place).abs() < h, "the caret is at {y} after Enter");
}

/// A screen reader calls a control a button, a tab or a switch. Without a role it says "group".
#[test]
fn a_screen_reader_hears_what_a_control_is() {
    fn groups(n: &serde_json::Value, out: &mut Vec<String>) {
        let press = n["actions"].as_array().is_some_and(|a| a.iter().any(|a| a == "click"));
        if press && n["role"] == "group" {
            out.push(n["key"].as_str().unwrap_or_default().to_string());
        }
        for c in n["children"].as_array().into_iter().flatten() {
            groups(c, out);
        }
    }
    let mut w = open("roles", (1280.0, 800.0), &[("Plan.md", "# Head\n\nwords #tag"), ("Sub/Deep.md", "x")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    let check = |w: &mut Win, at: &str| {
        w.frames(20);
        let mut out = Vec::new();
        groups(&w.rt.accessibility_json(), &mut out);
        // The column around the text only moves the caret to the end of the note.
        out.retain(|k| k != "doc-col");
        assert!(out.is_empty(), "{at}: {out:?}");
    };
    check(&mut w, "files");
    w.act(|s, _| s.notice = Some("words".into()));
    check(&mut w, "notice");
    w.press("notice-x");
    w.press("panel-search");
    w.typed("words");
    check(&mut w, "search");
    w.act(|s, _| s.query = Default::default());
    assert!(w.shows("tag-tag"));
    check(&mut w, "tags");
    w.press("search-close");
    for (button, menu) in [("vault-button", "vault-menu"), ("note-menu", "tree-menu"), ("fmt-more", "fmt-menu")] {
        w.press(button);
        assert!(w.shows(menu));
        check(&mut w, menu);
        w.key(Key::Escape, PLAIN);
    }
    w.rt.set_viewport((700.0, 800.0), 1.0);
    w.press("toggle-left");
    check(&mut w, "drawer");
    w.key(Key::Escape, PLAIN);
    w.rt.set_viewport((1280.0, 800.0), 1.0);
    w.key(Key::Command('p'), CMD);
    check(&mut w, "palette");
    w.key(Key::Escape, PLAIN);
    for (sec, name) in crate::app::SECS {
        w.act(move |s, _| {
            s.open_settings();
            s.set_sec = sec;
        });
        check(&mut w, name);
    }
    w.act(|s, _| s.set_sec = Sec::Appearance);
    w.press("pick-light");
    check(&mut w, "themes");
}

/// A file that is not an image does nothing in a note, so a notice says what a note takes.
#[test]
fn a_dropped_file_that_is_not_an_image_gives_a_notice() {
    let says = Some("Only images can go into a note: PNG, JPEG, GIF, WebP, BMP, SVG or AVIF.");
    let mut w = open("drop", (1000.0, 700.0), &[("Plan.md", "words")]);
    let from = w.root.with_file_name("from");
    std::fs::create_dir_all(&from).unwrap();
    for name in ["liste.txt", "blåbær.PNG"] {
        std::fs::write(from.join(name), "bytes").unwrap();
    }
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    let link = "![blåbær](attachments/blåbær.PNG)\nwords";
    for (files, notice, text) in [(vec!["liste.txt"], says, "words"), (vec!["blåbær.PNG"], None, link), (vec![], None, link)] {
        let paths: Vec<PathBuf> = files.iter().map(|f| from.join(f)).collect();
        w.rt.drag_files(paths.clone(), Some((600.0, 300.0)));
        w.frames(2);
        assert_eq!(w.act(|s, _| s.drop_over), files == ["blåbær.PNG"], "only an image lights the note");
        w.rt.drop_files(paths, Some((600.0, 300.0)));
        w.frames(2);
        assert_eq!(w.act(|s, _| s.notice.take()).as_deref(), notice, "{files:?}");
        assert_eq!(w.text(), text, "{files:?}");
    }
    // The image of a mixed drop goes in, and the notice is about the rest.
    let paths = vec![from.join("liste.txt"), from.join("blåbær.PNG")];
    w.rt.drop_files(paths, Some((600.0, 300.0)));
    w.frames(2);
    assert_eq!(w.act(|s, _| s.notice.take()).as_deref(), says);
    assert!(w.text().contains("attachments/blåbær%202.PNG"), "{}", w.text());
}

/// In a narrow window the sidebar opens over the note, and the note keeps its place. It closes
/// after a choice, a press beside it and Escape. A wide window keeps its own state.
#[test]
fn a_narrow_window_opens_the_sidebar_over_the_note() {
    let mut w = open("drawer", (700.0, 600.0), &[("Other.md", "other"), ("Plan.md", "words"), ("Sub/Deep.md", "deep")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    let text = w.rect("ln-0");
    assert!(!w.shows("sidebar") && !w.shows("vault-button"));
    for close in ["choice", "beside", "escape", "button"] {
        w.key(Key::Command('\\'), CMD);
        w.frames(30);
        assert!(w.shows("drawer") && w.shows("vault-button"), "{close}");
        assert_eq!(w.rect("ln-0"), text, "the note stays where it is");
        w.press("dir:Sub");
        assert!(w.act(|s, _| s.drawer), "a folder opens in the drawer");
        match close {
            "choice" => w.press("file:Other.md"),
            "beside" => w.press_at(600.0, 300.0),
            "escape" => w.key(Key::Escape, PLAIN),
            _ => w.press("toggle-left"),
        }
        assert!(!w.act(|s, _| s.drawer), "{close}");
        w.frames(30);
        let active = w.act(|s, _| s.active.clone()).unwrap();
        assert_eq!(active, if close == "choice" { "Other.md" } else { "Plan.md" }, "{close}");
        assert_eq!(w.focused().as_deref(), Some("editor"), "{close}");
        w.act(|s, tx| s.open_file("Plan.md", None, tx));
    }
    w.rt.set_viewport((1000.0, 600.0), 1.0);
    w.frames(2);
    assert!(w.shows("sidebar"), "the wide window still has its sidebar");
}

/// An empty search field lists the tags. A press on a tag searches for it.
#[test]
fn the_search_starts_with_the_tags() {
    let mut w = open("tags", (1000.0, 700.0), &[("Other.md", "#tur på fjellet"), ("Plan.md", "words #tur #sjø")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.press("panel-search");
    assert!(w.shows("tag-tur") && w.shows("tag-sjø"));
    w.press("tag-tur");
    assert_eq!(w.act(|s, _| s.query.text.clone()), "#tur");
    assert!(w.shows("res-1") && !w.shows("tag-sjø"));
    w.key(Key::Escape, PLAIN);
    assert!(w.shows("tree") && !w.shows("results"));
}

/// The names of the lines in the menu that is open, from the top.
fn menu_lines(w: &mut Win) -> Vec<String> {
    w.frames(20);
    let mut lines: Vec<(f32, String)> = w.rt.elements().into_iter().filter(|e| !e.exiting).filter_map(|e| Some((e.rect[1], e.key?.to_string()))).filter(|(_, k)| k.starts_with("tm-")).collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines.into_iter().map(|(_, k)| k).collect()
}

/// The same menu opens from the button of the note, a tab and a row of the tree. Each one has
/// what belongs to its place.
#[test]
fn a_note_has_one_menu_in_three_places() {
    let mut w = open("note-menu", (1280.0, 700.0), &[("Plan.md", "words"), ("Sub/Deep.md", "deep")]);
    w.act(|s, tx| {
        s.open_file("Sub/Deep.md", None, tx);
        s.open_file("Plan.md", None, tx);
    });
    w.press("note-menu");
    assert_eq!(menu_lines(&mut w), ["tm-outline", "tm-rename", "tm-pin", "tm-lock", "tm-trash"]);
    w.press("tm-outline");
    assert!(w.shows("outline"));
    w.secondary("tab:Sub/Deep.md");
    assert_eq!(menu_lines(&mut w), ["tm-rename", "tm-pin", "tm-close", "tm-trash"]);
    w.press("tm-pin");
    assert_eq!((w.act(|s, _| s.pinned_notes()), notes(&mut w).0), (vec!["Sub/Deep.md".to_string()], "Plan.md".to_string()));
    w.secondary(&crate::folders::row_key("file", "Sub/Deep.md"));
    assert_eq!(menu_lines(&mut w), ["tm-rename", "tm-pin", "tm-new", "tm-root", "tm-trash"]);
    // Rename opens the note, with its name in the tab ready to change.
    w.press("tm-rename");
    w.typed("Dypt");
    w.key(Key::Enter, PLAIN);
    assert_eq!(notes(&mut w), ("Sub/Dypt.md".into(), vec!["Plan.md".into(), "Sub/Dypt.md".into()]));
    // A narrow window has no room for the outline, so its menu does not offer it.
    w.rt.set_viewport((700.0, 700.0), 1.0);
    w.frames(2);
    w.press("note-menu");
    assert_eq!(menu_lines(&mut w)[0], "tm-rename");
}

/// The menu under the note has the formats without a button. A choice changes the note, and the
/// note takes the keys again.
#[test]
fn the_format_menu_changes_the_note() {
    let mut w = open("format-menu", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    for (line, want) in [("fmt-strike", "~~words~~"), ("fmt-code", "`words`"), ("fmt-wiki", "[[words]]"), ("fmt-numbers", "1. words"), ("fmt-quote", "> words")] {
        w.act(|s, _| {
            s.cur_edit().replace_text("words");
            s.after_edit();
        });
        w.key(Key::Command('a'), CMD);
        w.press("fmt-more");
        w.press(line);
        assert!(w.act(|s, _| !s.fmt_menu), "{line}");
        assert_eq!(w.text(), want, "{line}");
        assert_eq!(w.focused().as_deref(), Some("editor"), "{line}");
    }
}

/// The arrow keys go through the lines of a menu, and Enter runs the line.
#[test]
fn the_arrow_keys_work_in_a_menu() {
    let mut w = open("menu-arrows", (1280.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.press("note-menu");
    // The first key marks the first line.
    for key in [Key::Down, Key::Down, Key::Up, Key::Enter] {
        w.key(key, PLAIN);
    }
    let first = w.act(|s, _| (s.tree_menu.is_none(), s.persist.right_open, s.renaming.is_some()));
    assert_eq!(first, (true, true, false), "Enter on the first line shows the outline");
    assert_eq!(w.text(), "words");
    w.typed("x");
    assert_eq!(w.text(), "xwords", "the note takes the keys again");
}

/// A list in the settings opens on its value. The arrow keys and Enter pick another one, and
/// Escape closes only the list.
#[test]
fn a_list_in_the_settings_picks_a_value() {
    let mut w = open("lists", (1000.0, 700.0), &[("Plan.md", "words"), ("Sub/Deep.md", "deep")]);
    w.act(|s, _| {
        s.settings_mut().theme = "light".into();
        s.open_settings();
    });
    w.press("pick-light");
    assert!(w.shows("pick-menu"));
    assert_eq!(w.focused().as_deref(), Some("pick-0"), "Paper is on");
    // The first key marks the value that is on, and the second one goes to the next.
    w.key(Key::Down, PLAIN);
    w.key(Key::Down, PLAIN);
    w.key(Key::Enter, PLAIN);
    assert_eq!(w.act(|s, _| (s.theme_id(false), s.picking.clone())), ("white".into(), None));
    w.press("pick-light");
    w.key(Key::Escape, PLAIN);
    assert_eq!(w.act(|s, _| (s.settings_open, s.picking.clone())), (true, None));
    // A press beside the list closes it, and does nothing else.
    w.press("pick-light");
    w.press("nav-Editor");
    assert_eq!(w.act(|s, _| (s.set_sec == Sec::Appearance, s.picking.clone())), (true, None));
    // A dark theme shows at once, because the mode follows the pick.
    w.press("pick-dark");
    w.press("pick-2");
    assert_eq!(w.act(|s, _| (s.theme_id(true), s.settings().theme.clone())), ("nord".into(), "dark".into()));
    w.press("nav-Files & links");
    w.press("pick-new-in");
    w.press("pick-1");
    assert_eq!(w.act(|s, _| s.settings().new_folder.clone()), "Sub");
    w.press("nav-Sync & backup");
    w.press("pick-provider");
    w.press("pick-2");
    assert_eq!(w.act(|s, _| s.settings().sync.provider.clone()), "hetzner");
    w.press("pick-region");
    w.press("pick-1");
    assert!(w.shows("f-ep"));
    w.press("test");
    let says = w.act(|s, _| match &s.sync_status {
        crate::app::SyncStatus::Error { msg, .. } => msg.clone(),
        _ => String::new(),
    });
    assert_eq!(says, "Fill in Bucket, Access key ID and Secret access key.");
}

/// The welcome screen lists the folders. The cross takes one off the list and leaves it on disk.
#[test]
fn a_folder_goes_off_the_list_of_the_welcome_screen() {
    let mut w = open("forget", (1000.0, 700.0), &[("Plan.md", "words")]);
    w.act(|s, tx| s.go_welcome(tx));
    w.frames(30);
    let listed = w.act(|s, _| s.persist.vaults.len());
    let i = w.act(|s, _| s.persist.vaults.iter().position(|v| v.name == "notes")).unwrap();
    w.press(&format!("recent-{i}/forget"));
    assert_eq!(w.act(|s, _| (s.persist.vaults.len(), s.screen == crate::app::Screen::Welcome)), (listed - 1, true));
    assert!(w.root.join("Plan.md").exists());
}

/// A press on an empty part of the window leaves the keys in the note, and the note stays where
/// it is, also when its caret is out of sight.
#[test]
fn a_press_on_an_empty_part_of_the_window_leaves_the_keys_in_the_note() {
    let long: String = (1..=120).map(|i| format!("line {i}\n\n")).collect();
    let mut w = open("empty-press", (1000.0, 700.0), &[("Plan.md", &long)]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.scroll(-1500.0);
    let top = w.rect("editor")[1];
    assert!(top < -1000.0, "the caret is out of sight: {top}");
    let side = w.rect("sidebar");
    for (what, (x, y)) in [("the count of words", w.rt.find("words").unwrap()), ("the line under the note", (520.0, 690.0)), ("the title bar", (760.0, 20.0)), ("the sidebar", (side[0] + 120.0, side[1] + side[3] - 40.0))] {
        w.press_at(x, y);
        w.frames(30);
        assert_eq!(w.focused().as_deref(), Some("editor"), "a press on {what}");
        assert_eq!(w.rect("editor")[1], top, "a press on {what} leaves the note in place");
    }
    // The search field gives its keys to the note too.
    w.press("panel-search");
    assert_eq!(w.focused().as_deref(), Some("search"));
    w.press_at(760.0, 20.0);
    w.frames(2);
    assert_eq!(w.focused().as_deref(), Some("editor"));
}

/// The text of a note lands at once. No line slides in from its old place, and no old text stays
/// under the new text while it fades. The rows of the outline do the same.
#[test]
fn the_text_of_a_note_lands_at_once() {
    /// Each text of the note and of the outline, with its place and how solid it is.
    fn page(w: &Win) -> Vec<(String, [f32; 4], f32)> {
        let shows = |e: &rune::ElementInfo| ["doc-content", "outline-list"].iter().any(|part| e.path.contains(part));
        w.rt.elements().into_iter().filter(shows).filter_map(|e| Some((e.text?, e.rect, e.opacity))).collect()
    }
    let words = "word ".repeat(60);
    let one = format!("# One\n\n{words}\n\n## Part\n\nlast");
    let two = format!("# Two\n\nshort\n\n## Part\n\n{words}\n\n## List\n\n- a\n- b\n\n[[One]] is the last");
    let mut w = open("lands", (1280.0, 900.0), &[("One.md", &one), ("Two.md", &two)]);
    w.act(|s, tx| s.open_file("Two.md", None, tx));
    w.act(|s, tx| s.open_file("One.md", None, tx));
    w.act(|s, _| s.persist.right_open = true);
    w.frames(60);
    let steps: [(&str, fn(&mut Win)); 11] = [
        ("another note", |w| w.press("tab:Two.md")),
        ("the preview", |w| w.key(Key::Command('e'), CMD)),
        ("another note in the preview", |w| w.press("tab:One.md")),
        ("the source", |w| w.key(Key::Command('e'), CMD)),
        ("a new line", |w| w.key(Key::Enter, PLAIN)),
        ("a line less", |w| w.key(Key::Backspace, PLAIN)),
        ("a new line in focus mode", |w| {
            w.key(Key::Command('.'), CMD);
            w.frames(60);
            w.key(Key::Enter, PLAIN);
        }),
        ("the end of focus mode", |w| {
            w.key(Key::Escape, PLAIN);
            w.frames(60);
        }),
        ("a new note", |w| w.key(Key::Command('n'), CMD)),
        ("no note", |w| {
            // The outline goes with the last note, and as a part around the text it can fade.
            w.key(Key::Enter, PLAIN);
            w.act(|s, _| s.persist.right_open = false);
            w.frames(60);
            for note in ["Untitled.md", "Two.md", "One.md"] {
                w.press(&format!("tab:{note}/x"));
            }
        }),
        ("the first note", |w| w.press("file:Two.md")),
    ];
    for (what, step) in steps {
        step(&mut w);
        let first = page(&w);
        w.frames(60);
        assert_eq!(first, page(&w), "{what}");
    }
}

/// Focus mode shows the same page without the parts around it. The paragraph with the caret stays
/// on screen when focus mode starts and when it ends, also far down in a long note, and no second
/// copy of the text shows while the parts fade.
#[test]
fn focus_mode_keeps_your_place_in_a_long_note() {
    let long: String = (1..=120).map(|i| format!("line {i}\n\n")).collect();
    let mut w = open("focus-place", (1000.0, 700.0), &[("Plan.md", &long)]);
    w.act(|s, tx| s.open_file("Plan.md", None, tx));
    w.scroll(-1500.0);
    w.press_at(520.0, 400.0);
    w.frames(30);
    let line = |w: &mut Win| {
        let n = w.act(|s, _| {
            let caret = s.cur_edit().focus;
            crate::md::line_col(s.active_text(), caret).0
        });
        (n, w.rect(&format!("ln-{n}"))[1])
    };
    let (n, y) = line(&mut w);
    assert!(n > 40, "the caret is far down: {n}");
    for what in ["starts", "ends"] {
        w.key(Key::Command('.'), CMD);
        let copies = w.rt.elements().iter().filter(|e| e.key.as_deref() == Some("source")).count();
        assert_eq!(copies, 1, "one copy of the text shows when focus mode {what}");
        w.frames(60);
        let (now, at) = line(&mut w);
        assert_eq!(now, n);
        assert!((60.0..620.0).contains(&at), "the line is on screen when focus mode {what}: {at}, before {y}");
    }
    assert_eq!(line(&mut w).1, y, "the note is back where it was");
}

/// The line you type in stays clear of the hint of focus mode, also with typewriter scrolling
/// off, and also when the line is at the bottom of the window when focus mode starts.
#[test]
fn the_caret_stays_clear_of_the_hint_of_focus_mode() {
    let long: String = (1..=120).map(|i| format!("line {i}\n\n")).collect();
    for typewriter in [true, false] {
        let mut w = open("focus-hint", (1000.0, 700.0), &[("Plan.md", &long)]);
        w.act(|s, tx| {
            s.persist.settings.typewriter = typewriter;
            s.open_file("Plan.md", None, tx);
        });
        w.scroll(-1500.0);
        w.press_at(520.0, 640.0);
        w.frames(30);
        let caret = |w: &mut Win, what: &str| {
            w.frames(60);
            let [_, y, _, h] = w.rt.elements().into_iter().find(|e| e.key.as_deref() == Some("editor")).and_then(|e| e.caret).expect("the note has the keys");
            let hint = w.rect("focus-hint")[1];
            assert!(y > 60.0 && y + h < hint - 20.0, "typewriter {typewriter}, {what}: the caret is at {y} to {}, the hint at {hint}", y + h);
        };
        w.key(Key::Command('.'), CMD);
        caret(&mut w, "at the start");
        for _ in 0..12 {
            w.key(Key::Enter, PLAIN);
        }
        w.typed("words");
        caret(&mut w, "after 12 lines");
    }
}

/// A paragraph can be higher than the window. The row of the caret in it stays on screen when
/// focus mode starts and when it ends.
#[test]
fn focus_mode_keeps_the_row_of_a_long_paragraph() {
    let long = format!("start\n\n{}\n\nend\n", "one two three ".repeat(400));
    let mut w = open("focus-row", (1000.0, 700.0), &[("Plan.md", &long)]);
    w.act(|s, tx| {
        s.persist.settings.typewriter = false;
        s.open_file("Plan.md", None, tx);
    });
    w.scroll(-900.0);
    for at in [120.0, 400.0, 640.0] {
        for (what, key, mods) in [("starts", Key::Command('.'), CMD), ("ends", Key::Command('.'), CMD), ("starts", Key::Command('.'), CMD), ("ends with Esc", Key::Escape, PLAIN)] {
            // At the end, the note moves up, so a row at the top edge is the one that can go.
            w.press_at(520.0, if what == "starts" { at } else { 60.0 });
            w.frames(30);
            w.key(key, mods);
            w.frames(60);
            let top = if what == "starts" { 0.0 } else { crate::ui::BAR_H };
            let [_, y, _, h] = w.rt.elements().into_iter().find(|e| e.key.as_deref() == Some("editor")).and_then(|e| e.caret).expect("the note has the keys");
            assert!(y > top && y + h < 700.0, "a press at {at}, focus mode {what}: the caret is at {y}");
        }
    }
}
