//! Data safety: Quire never loses, mixes up or silently changes the text of a note. Each test
//! runs the app in its own empty home.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rune::{Env, Runtime, Tx};

use crate::app::{App, Mode};

/// An empty home folder for one test. It goes away at the end.
struct Home {
    dir: PathBuf,
    _env: std::sync::MutexGuard<'static, ()>,
}

impl Home {
    fn new(tag: &str) -> Home {
        let env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("quire-data-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // SAFETY: the ENV lock keeps other tests that read these variables out.
        unsafe {
            std::env::set_var("HOME", &dir);
            std::env::set_var("XDG_CONFIG_HOME", dir.join("cfg"));
            std::env::set_var("XDG_DATA_HOME", dir.join("data"));
        }
        // No sample notes and no update check.
        std::fs::create_dir_all(dir.join("cfg/quire")).unwrap();
        std::fs::write(dir.join("cfg/quire/state.json"), r#"{"seeded":true,"settings":{"check_updates":false}}"#).unwrap();
        Home { dir, _env: env }
    }

    /// Makes a folder with these notes.
    fn folder(&self, name: &str, notes: &[(&str, &str)]) -> PathBuf {
        let root = self.dir.join(name);
        std::fs::create_dir_all(&root).unwrap();
        for (p, t) in notes {
            put(&root, p, t.as_bytes());
        }
        root
    }

    /// The app with `root` open. The tests fill the watcher's inbox themselves.
    fn open(&self, root: &Path) -> Runtime<App> {
        let mut rt = Runtime::new(crate::app::init(), crate::ui::view, (1280.0, 800.0), Env { system_dark: false, scale: 1.0 });
        rt.update(|s, tx| {
            s.open_vault(root.to_path_buf(), tx);
            s.watcher = Some(crate::watch::Watcher::idle());
            s.mode = Mode::Source;
        });
        rt
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn disk(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| format!("<{rel}: {e}>"))
}

/// Runs `f` on the app and gives its answer.
fn with<T>(rt: &mut Runtime<App>, f: impl FnOnce(&mut App, &mut Tx) -> T) -> T {
    let mut out = None;
    rt.update(|s, tx| out = Some(f(s, tx)));
    out.unwrap()
}

/// Types at the caret of the open note, as the editor does.
fn type_text(s: &mut App, t: &str) {
    s.cur_edit().insert(t);
    s.after_edit();
}

/// Saves the notes and waits for the writer.
fn save(s: &mut App) {
    s.flush_notes();
    s.writer.wait(Duration::from_secs(5));
}

/// The active note's text, in the folder copy and in the editor.
fn texts(s: &mut App) -> (String, String) {
    (s.active_text().to_string(), s.cur_edit().text.clone())
}

fn rename_to(s: &mut App, name: &str, tx: &mut Tx) {
    s.start_rename(tx);
    s.renaming.as_mut().unwrap().replace_text(name);
    s.commit_rename(tx);
}

// ---------- Failed saves ----------

/// A folder in place of the note makes each save fail, for any user.
fn block(root: &Path, rel: &str) {
    std::fs::remove_file(root.join(rel)).unwrap();
    std::fs::create_dir(root.join(rel)).unwrap();
}

/// Waits until `ok` holds, for at most 5 seconds.
fn wait_for(ok: impl Fn() -> bool) -> bool {
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while !ok() {
        if std::time::Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

#[test]
fn a_failed_save_is_tried_again() {
    let home = Home::new("retry");
    let root = home.folder("Notes", &[("Draft.md", "one")]);
    let mut rt = home.open(&root);
    rt.poll = Some(|s: &mut App, t, tx| s.poll(t, tx));
    let woken = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let w = woken.clone();
    with(&mut rt, |s, tx| {
        s.writer.set_waker(std::sync::Arc::new(move || {
            w.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));
        s.open_file("Draft.md", None, tx);
        block(&root, "Draft.md");
        type_text(s, "typed ");
        save(s);
    });
    rt.frame(1.0 / 60.0);
    let notice = with(&mut rt, |s, _| s.notice.take().unwrap_or_default());
    assert!(notice.starts_with("Could not save Draft.md: ") && notice.ends_with(" Quire tries again."), "{notice}");
    assert!(woken.load(std::sync::atomic::Ordering::SeqCst) > 0, "the error wakes the app");
    // The disk works again. The user does nothing, and the text still gets there.
    std::fs::remove_dir(root.join("Draft.md")).unwrap();
    assert!(wait_for(|| disk(&root, "Draft.md") == "typed one"));
    with(&mut rt, |s, _| assert!(wait_for(|| !s.writer.is_unsaved(&root, "Draft.md"))));
    rt.frame(1.0 / 60.0);
    assert_eq!(with(&mut rt, |s, _| s.notice.take()).as_deref(), Some("Quire saved Draft.md."));
}

#[test]
fn a_failed_save_is_tried_again_at_quit() {
    let home = Home::new("quit");
    let root = home.folder("Notes", &[("Draft.md", "one")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Draft.md", None, tx);
        block(&root, "Draft.md");
        type_text(s, "typed ");
        save(s);
        std::fs::remove_dir(root.join("Draft.md")).unwrap();
        s.flush_all();
        assert_eq!(disk(&root, "Draft.md"), "typed one");
    });
}

#[test]
fn an_outside_change_keeps_text_that_is_not_saved() {
    let home = Home::new("failout");
    let root = home.folder("Notes", &[("Draft.md", "one")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Draft.md", None, tx);
        block(&root, "Draft.md");
        type_text(s, "typed ");
        save(s);
        // The watcher sees the note go, then come back with its old text.
        s.watcher.as_ref().unwrap().inbox.lock().unwrap().removed.push("Draft.md".into());
        s.apply_outside_changes();
        s.watcher.as_ref().unwrap().inbox.lock().unwrap().changed.push(("Draft.md".into(), "one".into()));
        s.apply_outside_changes();
        assert_eq!(s.active_text(), "typed one");
    });
}

#[test]
fn a_deleted_note_does_not_come_back_with_a_later_try() {
    let home = Home::new("gone");
    let root = home.folder("Notes", &[("Draft.md", "one"), ("Old/Plan.md", "two")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        for p in ["Draft.md", "Old/Plan.md"] {
            s.open_file(p, None, tx);
            block(&root, p);
            type_text(s, "typed ");
        }
        save(s);
        s.delete_path("Draft.md");
        s.delete_folder("Old");
        s.writer.wait(Duration::from_secs(5));
        assert!(!s.writer.is_unsaved(&root, "Draft.md") && !s.writer.is_unsaved(&root, "Old/Plan.md"));
        s.flush_all();
        assert!(!root.join("Draft.md").exists() && !root.join("Old").exists());
    });
}

// ---------- Folder switches ----------

#[test]
fn the_open_folder_opens_again_with_its_newest_text() {
    let home = Home::new("again");
    let root = home.folder("Notes", &[("Draft.md", "one")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Draft.md", None, tx);
        type_text(s, "typed ");
        s.open_vault(root.clone(), tx);
        s.open_file("Draft.md", None, tx);
        assert_eq!(s.active_text(), "typed one");
        type_text(s, "more ");
        save(s);
        assert_eq!(disk(&root, "Draft.md"), "more typed one");
        // A new name still on its way to the disk counts too.
        rename_to(s, "Plan", tx);
        s.open_vault(root.clone(), tx);
        assert_eq!(s.files().keys().collect::<Vec<_>>(), ["Plan.md"]);
        assert_eq!(s.tabs, ["Plan.md"]);
    });
}

#[test]
fn a_failed_save_survives_a_folder_switch() {
    let home = Home::new("failswitch");
    let a = home.folder("A", &[("Draft.md", "one")]);
    let b = home.folder("B", &[("Draft.md", "two")]);
    let mut rt = home.open(&a);
    with(&mut rt, |s, tx| {
        s.open_file("Draft.md", None, tx);
        block(&a, "Draft.md");
        type_text(s, "typed ");
        s.open_vault(b.clone(), tx);
        s.open_file("Draft.md", None, tx);
        assert_eq!(s.active_text(), "two", "the text stays with its folder");
        s.open_vault(a.clone(), tx);
        s.open_file("Draft.md", None, tx);
        assert_eq!(s.active_text(), "typed one");
        std::fs::remove_dir(a.join("Draft.md")).unwrap();
        assert!(wait_for(|| disk(&a, "Draft.md") == "typed one"));
        assert_eq!(disk(&b, "Draft.md"), "two");
    });
}

/// Locks the open note with a password.
fn lock(s: &mut App, tx: &mut Tx) {
    for k in ["lock-pass", "lock-repeat"] {
        s.field(k, String::new).replace_text("tiger lily");
    }
    s.lock_note(tx);
}

#[test]
fn an_unlocked_note_stays_in_its_folder() {
    let home = Home::new("unlocked");
    let a = home.folder("A", &[("Diary.md", "secret of A")]);
    let b = home.folder("B", &[("Diary.md", "text of B")]);
    let mut rt = home.open(&a);
    with(&mut rt, |s, tx| {
        s.open_file("Diary.md", None, tx);
        lock(s, tx);
        assert_eq!(s.active_text(), "secret of A");
        // The other folder has a note at the same path.
        s.open_vault(b.clone(), tx);
        s.open_file("Diary.md", None, tx);
        assert_eq!(s.active_text(), "text of B");
        type_text(s, "typed ");
        save(s);
        assert_eq!(disk(&b, "Diary.md"), "typed text of B");
        // The note is locked when its folder opens again.
        s.open_vault(a.clone(), tx);
        assert!(s.note_locked("Diary.md"));
    });
}

#[test]
fn a_folder_opens_without_the_state_of_the_one_before() {
    let home = Home::new("reset");
    let a = home.folder("A", &[("Note.md", "a"), ("img/x.png", "png")]);
    let b = home.folder("B", &[("Note.md", "b"), ("pics/x.png", "png")]);
    let embed = crate::md::Img { alt: String::new(), src: "x.png".into(), embed: true };
    let file = |s: &App| match s.image_source(&embed) {
        crate::images::Source::File(p) => p,
        _ => PathBuf::new(),
    };
    let mut rt = home.open(&a);
    with(&mut rt, |s, tx| {
        s.open_file("Note.md", None, tx);
        assert_eq!(file(s), a.join("img/x.png"));
        s.prev_head = 7;
        s.start_new_folder("", tx);
        s.open_tree_menu(crate::folders::MenuOn::Note("Note.md".into()), 1.0, 1.0);
        s.ask_lock(tx);
        s.unlock_error = Some("The password does not open this note.".into());
        s.field("unlock-pass", String::new).replace_text("tiger lily");
        s.dragging = Some(crate::folders::DragNote { path: "Note.md".into(), x: 0.0, y: 0.0, active: true, target: None, pin: false });
        s.open_vault(b.clone(), tx);
        s.open_file("Note.md", None, tx);
        assert_eq!(file(s), b.join("pics/x.png"));
        assert_eq!(s.prev_head, 0);
        assert!(s.new_folder.is_none() && s.tree_menu.is_none() && s.dragging.is_none());
        assert!(s.lock_dialog.is_none() && s.unlock_error.is_none() && !s.fields.contains_key("unlock-pass"));
    });
}

#[test]
fn the_sample_notes_come_back_without_a_loss_in_the_open_folder() {
    let home = Home::new("sample");
    let root = home.folder("Notes", &[("Draft.md", "one"), ("Other.md", "two")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Other.md", None, tx);
        s.open_file("Draft.md", None, tx);
        s.pin("Other.md");
        type_text(s, "typed ");
        s.reset_sample(tx);
        assert_eq!(s.tabs, crate::sample::TABS);
        assert_eq!(disk(&root, "Draft.md"), "typed one");
        s.open_vault(root.clone(), tx);
        assert_eq!(s.tabs, ["Other.md", "Draft.md"]);
        assert_eq!(s.pinned, ["Other.md"]);
    });
}

#[test]
fn an_edited_sample_note_goes_to_the_trash_when_the_sample_comes_back() {
    let home = Home::new("sampletrash");
    let root = home.folder("Notes", &[]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.reset_sample(tx);
        let sample = s.vault.as_ref().unwrap().path.clone();
        let first = disk(&sample, "Ideas.md");
        s.open_file("Ideas.md", None, tx);
        type_text(s, "my own words ");
        s.reset_sample(tx);
        assert_eq!(disk(&sample, "Ideas.md"), first);
        assert_eq!(disk(&sample, ".trash/Ideas.md"), format!("my own words {first}"));
        // A note that nobody edited leaves no copy.
        assert_eq!(std::fs::read_dir(sample.join(".trash")).unwrap().count(), 1);
    });
}

// ---------- Renames and moves ----------

/// "blåbær" in Latin-1, so the file is not UTF-8 and Quire does not show it.
const LATIN1: &[u8] = b"bl\xe5b\xe6r";

#[test]
fn a_rename_never_replaces_a_file() {
    let home = Home::new("clobber");
    let root = home.folder("Notes", &[("Draft.md", "one"), ("Taken.md", "two")]);
    put(&root, "Old.md", LATIN1);
    put(&root, "Archive/Draft.md", LATIN1);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Draft.md", None, tx);
        rename_to(s, "Old", tx);
        assert_eq!(s.notice.take().as_deref(), Some("The folder root already has a file named Old.md."));
        rename_to(s, "Taken", tx);
        assert_eq!(s.notice.take().as_deref(), Some("The folder root already has a note named Taken."));
        s.move_note("Draft.md", "Archive", tx);
        assert_eq!(s.notice.take().as_deref(), Some("Archive already has a file named Draft.md."));
        assert_eq!(s.active.as_deref(), Some("Draft.md"));
        save(s);
    });
    assert_eq!(std::fs::read(root.join("Old.md")).unwrap(), LATIN1);
    assert_eq!(std::fs::read(root.join("Archive/Draft.md")).unwrap(), LATIN1);
    assert_eq!((disk(&root, "Draft.md"), disk(&root, "Taken.md")), ("one".into(), "two".into()));
}

#[test]
fn a_rename_that_the_disk_refuses_changes_nothing() {
    let home = Home::new("refused");
    let root = home.folder("Notes", &[("Draft.md", "one"), ("Index.md", "[[Draft]]"), ("Drafts/A.md", "a")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Draft.md", None, tx);
        // Another app deletes the note, and a file takes the place of the folder.
        std::fs::remove_file(root.join("Draft.md")).unwrap();
        rename_to(s, "Plan", tx);
        assert!(s.notice.take().unwrap().starts_with("Could not rename Draft: "));
        put(&root, "Draft.md", b"one");
        std::fs::remove_dir_all(root.join("Drafts")).unwrap();
        put(&root, "Drafts", b"a file");
        s.move_note("Draft.md", "Drafts", tx);
        assert!(s.notice.take().unwrap().starts_with("Could not rename Draft: "));
        assert_eq!((s.active.as_deref(), s.active_text()), (Some("Draft.md"), "one"));
        assert_eq!(s.files()["Index.md"], "[[Draft]]");
        type_text(s, "typed ");
        save(s);
        assert_eq!(disk(&root, "Draft.md"), "typed one");
    });
}

#[test]
fn a_note_that_could_not_be_saved_takes_a_name_that_works() {
    let home = Home::new("badname");
    let root = home.folder("Notes", &[("Draft.md", "one")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.new_note(Some("Bad"), tx);
        std::fs::create_dir(root.join("Bad.md")).unwrap();
        type_text(s, "typed");
        save(s);
        std::fs::remove_dir(root.join("Bad.md")).unwrap();
        rename_to(s, "Good", tx);
        assert_eq!(s.active.as_deref(), Some("Good.md"));
        assert!(wait_for(|| disk(&root, "Good.md") == "# Bad\n\ntyped"));
        s.flush_all();
        assert!(!root.join("Bad.md").exists());
    });
}

/// A hard link gives two names to one file, as `Draft.md` and `draft.md` are on a disk that
/// ignores case. The link fails on such a disk, and the test is right there too.
#[cfg(unix)]
#[test]
fn a_rename_can_change_only_the_case() {
    let home = Home::new("case");
    let root = home.folder("Notes", &[("Draft.md", "one"), ("Index.md", "[[Draft]] [[draft|x]]")]);
    let mut rt = home.open(&root);
    let _ = std::fs::hard_link(root.join("Draft.md"), root.join("draft.md"));
    with(&mut rt, |s, tx| {
        s.open_file("Draft.md", None, tx);
        rename_to(s, "draft", tx);
        assert_eq!((s.notice.take(), s.active.as_deref()), (None, Some("draft.md")));
        save(s);
        let mut names: Vec<String> = std::fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["Index.md", "draft.md"]);
        assert_eq!((disk(&root, "draft.md"), disk(&root, "Index.md")), ("one".into(), "[[draft]] [[draft|x]]".into()));
    });
}

#[test]
fn a_rename_changes_only_the_links_to_that_note() {
    let home = Home::new("links");
    let index = "[[Plan]] [[ plan |the plan]] [[B/Plan]] [[B/Plan|b]] [[A/Plan]] [[Plans]]";
    let root = home.folder("Notes", &[("A/Plan.md", "a"), ("B/Plan.md", "b"), ("Index.md", index)]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        // [[Plan]] is the first note with that name, A/Plan.md.
        s.open_file("B/Plan.md", None, tx);
        rename_to(s, "Budget", tx);
        assert_eq!(s.files()["Index.md"], "[[Plan]] [[ plan |the plan]] [[B/Budget]] [[B/Budget|b]] [[A/Plan]] [[Plans]]");
        s.open_file("A/Plan.md", None, tx);
        rename_to(s, "Goals", tx);
        assert_eq!(s.files()["Index.md"], "[[Goals]] [[Goals|the plan]] [[B/Budget]] [[B/Budget|b]] [[A/Goals]] [[Plans]]");
        save(s);
        assert_eq!(disk(&root, "Index.md"), s.files()["Index.md"]);
        // Another note with the new name comes first, so the link takes the path.
        s.open_file("B/Budget.md", None, tx);
        rename_to(s, "Goals", tx);
        assert_eq!(s.files()["Index.md"], "[[Goals]] [[Goals|the plan]] [[B/Goals]] [[B/Goals|b]] [[A/Goals]] [[Plans]]");
        s.new_note(Some("C/Todo"), tx);
        s.set_text("Index.md", "[[Todo]]".into());
        rename_to(s, "Goals", tx);
        assert_eq!(s.files()["Index.md"], "[[C/Goals]]");
        for (t, p) in [("Goals", "A/Goals.md"), ("C/Goals", "C/Goals.md"), ("b/goals", "B/Goals.md")] {
            assert_eq!(s.names.resolve(t), Some(p));
        }
    });
}

#[test]
fn a_move_leaves_the_links_that_still_work() {
    let home = Home::new("movelinks");
    let index = "[[Draft]] [[draft|d]] [[Old/Plan]] [[Plan]]";
    let root = home.folder("Notes", &[("Draft.md", "d"), ("Old/Plan.md", "p"), ("New/Plan.md", "q"), ("Index.md", index)]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.move_note("Draft.md", "Old", tx);
        assert_eq!(s.files()["Index.md"], index, "a name finds the note in each folder");
        // [[Plan]] points to New/Plan.md. After the move, Old/Plan.md is in the root.
        s.move_note("Old/Plan.md", "", tx);
        assert_eq!(s.files()["Index.md"], "[[Draft]] [[draft|d]] [[Plan]] [[Plan]]");
        s.set_text("Index.md", "[[Draft]] [[Old/Draft]]".into());
        s.move_note("Old/Draft.md", "New", tx);
        assert_eq!(s.files()["Index.md"], "[[Draft]] [[New/Draft]]");
        // The name finds another note after the move, so the link takes the path.
        s.new_note(Some("Old/Draft"), tx);
        s.set_text("Index.md", "[[Draft]]".into());
        s.move_note("New/Draft.md", "Place", tx);
        assert_eq!(s.names.resolve("Draft"), Some("Old/Draft.md"));
        assert_eq!(s.files()["Index.md"], "[[Place/Draft]]");
    });
}

// ---------- Today's journal entry ----------

/// The path of today's journal entry.
fn today() -> String {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let now = rune::LocalTime::at(ms);
    format!("Journal/{:04}-{:02}-{:02}.md", now.year, now.month, now.day)
}

#[test]
fn todays_entry_never_replaces_a_file() {
    let home = Home::new("today");
    let root = home.folder("Notes", &[("Draft.md", "one")]);
    let p = today();
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        // Another app made the entry a moment ago, and the watcher did not report it yet.
        put(&root, &p, b"written on the phone\n");
        s.open_today(tx);
        assert_eq!((s.active.as_deref(), s.active_text()), (Some(p.as_str()), "written on the phone\n"));
        type_text(s, "and here");
        save(s);
        assert_eq!(disk(&root, &p), "written on the phone\nand here");
    });
    // A file that is not UTF-8 stays, and a notice says why it does not open.
    put(&root, &p, LATIN1);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_today(tx);
        assert_eq!(s.notice.take().unwrap(), format!("Could not open {p}: stream did not contain valid UTF-8."));
        save(s);
        assert_eq!(std::fs::read(root.join(&p)).unwrap(), LATIN1);
    });
}

// ---------- Files on disk ----------

#[test]
fn a_save_keeps_the_line_ends_and_the_byte_order_mark() {
    let home = Home::new("crlf");
    let root = home.folder("Notes", &[]);
    put(&root, "Win.md", "\u{feff}# Blåbær\r\n\r\nfløte\r\n".as_bytes());
    put(&root, "Last.md", "no newline at the end".as_bytes());
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Win.md", None, tx);
        assert_eq!(s.active_text(), "# Blåbær\n\nfløte\n", "the editor sees plain line ends");
        let end = s.active_text().len();
        s.cur_edit().set_caret(end);
        type_text(s, "is 🍦\n");
        save(s);
        assert_eq!(disk(&root, "Win.md"), "\u{feff}# Blåbær\r\n\r\nfløte\r\nis 🍦\r\n");
        s.open_file("Last.md", None, tx);
        type_text(s, "Still ");
        save(s);
        assert_eq!(disk(&root, "Last.md"), "Still no newline at the end");
        rename_to(s, "Mac", tx);
        s.open_file("Win.md", None, tx);
        rename_to(s, "Windows", tx);
        type_text(s, "x");
        save(s);
        assert!(disk(&root, "Windows.md").contains("\r\nis 🍦\r\n"));
    });
    assert_eq!(crate::vault::load(&root).unwrap().files["Windows.md"].lines().next(), Some("# Blåbær"));
}

#[cfg(unix)]
#[test]
fn a_save_keeps_the_permissions_and_the_other_files() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new("mode");
    let root = home.folder("Notes", &[("Diary.md", "one"), ("pic.tmp", "mine"), ("Diary.tmp", "mine too")]);
    std::fs::set_permissions(root.join("Diary.md"), std::fs::Permissions::from_mode(0o600)).unwrap();
    // The longest name that a disk takes: 255 bytes.
    let long = format!("{}.md", "å".repeat(126));
    put(&root, &long, b"long");
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        for p in ["Diary.md", &long] {
            s.open_file(p, None, tx);
            type_text(s, "typed ");
        }
        save(s);
        s.writer.send(crate::vault::Op::WriteBytes { root: root.clone(), rel: "pic.png".into(), bytes: b"png".to_vec() });
        s.writer.wait(Duration::from_secs(5));
        assert_eq!(*s.writer.errors.lock().unwrap(), Vec::<String>::new());
    });
    assert_eq!((disk(&root, "Diary.md"), disk(&root, &long)), ("typed one".into(), "typed long".into()));
    assert_eq!(std::fs::metadata(root.join("Diary.md")).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!((disk(&root, "pic.tmp"), disk(&root, "Diary.tmp")), ("mine".into(), "mine too".into()));
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 5, "no temporary file is left");
}

// ---------- Locked notes ----------

#[test]
fn an_empty_note_locks() {
    let home = Home::new("emptylock");
    let root = home.folder("Notes", &[("Diary.md", "")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Diary.md", None, tx);
        lock(s, tx);
        s.writer.wait(Duration::from_secs(5));
        assert!(crate::lock::is_locked(&disk(&root, "Diary.md")));
        s.relock();
        assert!(s.note_locked("Diary.md"), "the password is needed again");
        s.field("unlock-pass", String::new).replace_text("tiger lily");
        s.unlock(tx);
        assert_eq!((s.note_unlocked("Diary.md"), s.active_text()), (true, ""));
    });
}

// ---------- Deleted notes ----------

#[test]
fn a_deleted_note_goes_to_the_trash_with_its_last_words() {
    let home = Home::new("trash");
    let root = home.folder("Notes", &[("Draft.md", "one"), ("Gone.md", "x")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Draft.md", None, tx);
        type_text(s, "typed ");
        s.delete_note();
        // A note that never reached the disk, and one that another app deleted.
        s.new_note(Some("Idea"), tx);
        s.delete_note();
        std::fs::remove_file(root.join("Gone.md")).unwrap();
        s.delete_path("Gone.md");
        s.writer.wait(Duration::from_secs(5));
        assert_eq!(*s.writer.errors.lock().unwrap(), Vec::<String>::new());
        assert_eq!((disk(&root, ".trash/Draft.md"), disk(&root, ".trash/Idea.md")), ("typed one".into(), "# Idea\n\n".into()));
        // A delete that fails says so.
        put(&root, "Draft.md", b"two");
        std::fs::remove_dir_all(root.join(".trash")).unwrap();
        put(&root, ".trash", b"a file");
        s.vault.as_mut().unwrap().files.insert("Draft.md".into(), "two".into());
        s.delete_path("Draft.md");
        s.writer.wait(Duration::from_secs(5));
        let errors = s.writer.errors.lock().unwrap().join("");
        assert!(errors.starts_with("Could not delete Draft.md: "), "{errors}");
        assert_eq!(disk(&root, "Draft.md"), "two");
    });
}

#[test]
fn a_note_deep_in_folders_goes_to_the_trash() {
    let home = Home::new("deep");
    let dir = format!("{}/{}", "å".repeat(60), "ø".repeat(60));
    let p = format!("{dir}/{}.md", "æ".repeat(60));
    let root = home.folder("Notes", &[(&p, "one")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, _| {
        for text in ["one", "two"] {
            put(&root, &p, text.as_bytes());
            s.vault.as_mut().unwrap().files.insert(p.clone(), text.into());
            s.delete_path(&p);
            // The next file has the same path, so this one goes first.
            s.writer.wait(Duration::from_secs(5));
        }
        s.delete_folder(&dir);
        s.writer.wait(Duration::from_secs(5));
        assert_eq!(*s.writer.errors.lock().unwrap(), Vec::<String>::new());
        let mut kept: Vec<String> = std::fs::read_dir(root.join(".trash")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        kept.sort();
        assert_eq!(kept.len(), 3, "{kept:?}");
        assert!(kept.iter().any(|n| n.ends_with(&format!("{}.md", "æ".repeat(60)))) && kept.iter().any(|n| n.ends_with("æ 2.md")), "{kept:?}");
    });
}

/// ".." is the folder above the documents folder. As the name of a new notes folder, it would
/// open everything that is there.
#[test]
fn a_new_folder_is_always_inside_the_documents_folder() {
    let home = Home::new("dots");
    let root = home.folder("notes", &[("A.md", "a")]);
    let mut rt = home.open(&root);
    for name in ["..", ".", " .. ", "../..", "", "Work"] {
        let path = with(&mut rt, |s, _| {
            s.creating = Some(rune::TextEdit::new(name));
            s.new_vault_path()
        });
        let last = path.file_name().unwrap_or_default();
        assert_eq!(path, crate::store::documents_dir().join(last), "{name:?}");
    }
}

// ---------- Names ----------

#[test]
fn a_name_that_quire_or_the_disk_refuses_gives_a_notice() {
    let home = Home::new("badnames");
    let root = home.folder("Notes", &[("Draft.md", "one")]);
    let long = "å".repeat(127);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Draft.md", None, tx);
        let dot = "Quire hides notes that start with a dot. Pick another name.";
        let length = "This name is too long. Pick a shorter name.";
        for (name, says) in [
            (".hidden", dot),
            ("..", dot),
            (" . ", dot),
            (".md", dot),
            ("Folder/.hidden", dot),
            (".dir/Note", dot),
            ("node_modules/Note", "Quire hides folders named node_modules. Pick another name."),
            (&long, length),
            (&format!("{long}{long}/Note"), length),
        ] {
            s.new_note(Some(name), tx);
            assert_eq!(s.notice.take().as_deref(), Some(says), "a new note {name}");
            if !name.contains('/') {
                rename_to(s, name, tx);
                assert_eq!(s.notice.take().as_deref(), Some(says), "a rename to {name}");
            }
        }
        for (name, says) in [
            (".dir", "Quire hides folders that start with a dot. Pick another name."),
            ("node_modules", "Quire hides folders named node_modules. Pick another name."),
            (&format!("{long}{long}"), length),
        ] {
            s.start_new_folder("", tx);
            s.new_folder.as_mut().unwrap().edit.replace_text(name);
            s.commit_new_folder();
            assert_eq!(s.notice.take().as_deref(), Some(says), "a new folder {name}");
        }
        assert_eq!((s.active.as_deref(), s.active_text()), (Some("Draft.md"), "one"));
        save(s);
        assert_eq!(s.files().keys().collect::<Vec<_>>(), ["Draft.md"]);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        assert_eq!(*s.writer.errors.lock().unwrap(), Vec::<String>::new());
    });
}

/// Each name that a note can get is there at the next start, with the text.
#[test]
fn a_note_is_there_again_with_each_name_it_can_get() {
    let home = Home::new("names");
    let root = home.folder("Notes", &[("Draft.md", "one")]);
    let long = "å".repeat(126);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        for (name, path) in [
            ("Blåbær og fløte 🍦", "Blåbær og fløte 🍦.md"),
            ("Bla\u{30a}bær", "Bla\u{30a}bær.md"),
            ("Hva nå?", "Hva nå?.md"),
            ("a\\b: c", "a-b- c.md"),
            ("#1 | [x]", "#1 | [x].md"),
            ("Ends with a dot.", "Ends with a dot..md"),
            ("  ", "Untitled.md"),
            ("Idea.md", "Idea.md"),
            ("Mål/2026/Plan.MD", "Mål/2026/Plan.md"),
            ("/../Up", "Up.md"),
            (&long, &format!("{long}.md")),
        ] {
            s.new_note(Some(name), tx);
            assert_eq!((s.active.as_deref(), s.notice.take()), (Some(path), None), "{name}");
        }
        rename_to(s, "Up again.md", tx);
        assert_eq!(s.active.as_deref(), Some("Up again.md"));
        save(s);
        assert_eq!(*s.writer.errors.lock().unwrap(), Vec::<String>::new());
        assert!(crate::vault::load(&root).unwrap().files.iter().eq(s.files().iter()));
    });
}

#[test]
fn a_link_makes_its_note_one_time() {
    let home = Home::new("links");
    let root = home.folder("Notes", &[("Idea.md", "one"), ("cat.png", "")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        for (link, path) in [("What: now", "What- now.md"), ("Mål/A: b|alias", "Mål/A- b.md"), ("Idea.md", "Idea.md"), ("mål/a: B", "Mål/A- b.md")] {
            for _ in 0..2 {
                s.open_link(link, tx);
                assert_eq!(s.active.as_deref(), Some(path), "{link}");
            }
        }
        // An image is no note.
        s.open_link("cat.png", tx);
        assert_eq!(s.files().keys().collect::<Vec<_>>(), ["Idea.md", "Mål/A- b.md", "What- now.md"]);
    });
}

// ---------- Two texts for one note ----------

/// Another app changed `rel`: the file and the watcher's report of it.
fn outside(s: &App, root: &Path, rel: &str, text: &str) {
    put(root, rel, text.as_bytes());
    s.watcher.as_ref().unwrap().inbox.lock().unwrap().changed.push((rel.into(), text.into()));
}

fn copy_of(name: &str) -> String {
    format!("{name} (conflict {}).md", crate::sync::device_name())
}

#[test]
fn both_texts_stay_when_another_app_changes_a_note_with_unsaved_edits() {
    let home = Home::new("twotexts");
    let root = home.folder("Notes", &[("Plan.md", "one"), ("Blåbær.md", "two"), ("Same.md", "three"), ("Gone.md", "four")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        for p in ["Plan.md", "Blåbær.md", "Same.md", "Gone.md"] {
            s.open_file(p, None, tx);
            type_text(s, "typed ");
        }
        outside(s, &root, "Plan.md", "from the phone");
        s.apply_outside_changes();
        // Saved by an old editor, not as UTF-8.
        put(&root, "Blåbær.md", LATIN1);
        // The same text needs no copy, whatever its line ends are.
        put(&root, "Same.md", b"\xef\xbb\xbftyped three");
        std::fs::remove_file(root.join("Gone.md")).unwrap();
        save(s);
        assert_eq!((disk(&root, "Plan.md"), disk(&root, &copy_of("Plan"))), ("typed one".into(), "from the phone".into()));
        assert_eq!((disk(&root, "Blåbær.md"), std::fs::read(root.join(copy_of("Blåbær"))).unwrap()), ("typed two".into(), LATIN1.to_vec()));
        assert_eq!(disk(&root, "Gone.md"), "typed four");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 6, "two copies, and no more");
        let mut told = s.writer.errors.lock().unwrap().clone();
        told.sort();
        let says = |p: &str| format!("Another app changed {p}.md. Quire kept both versions: {}.", copy_of(p));
        assert_eq!(told, [says("Blåbær"), says("Plan")]);
    });
}

#[test]
fn a_new_note_does_not_replace_a_file_that_another_app_made() {
    let home = Home::new("newtwice");
    let root = home.folder("Notes", &[]);
    let long = "å".repeat(126);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        for name in ["Plan", &long] {
            s.new_note(Some(name), tx);
            put(&root, &format!("{name}.md"), b"theirs");
        }
        save(s);
        assert_eq!((disk(&root, "Plan.md"), disk(&root, &copy_of("Plan"))), ("# Plan\n\n".into(), "theirs".into()));
        assert_eq!(disk(&root, &format!("{long}.md")), format!("# {long}\n\n"));
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 4, "a long name gets a copy too");
    });
}

/// Quire's own saves are no change from another app, also when they come fast.
#[test]
fn saves_make_no_copies_of_their_own() {
    let home = Home::new("own");
    let root = home.folder("Notes", &[("Plan.md", "one"), ("Index.md", "[[Plan]]")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Plan.md", None, tx);
        for i in 0..40 {
            type_text(s, "x");
            s.flush_notes();
            if i % 10 == 0 {
                rename_to(s, &format!("Plan {i}"), tx);
                s.toggle_task(0);
            }
        }
        lock(s, tx);
        type_text(s, "y");
        s.flush_notes();
        s.remove_password(tx);
        s.new_note(Some("New"), tx);
        type_text(s, "z");
        save(s);
        assert_eq!(s.files().keys().collect::<Vec<_>>(), ["Index.md", "New.md", "Plan 30.md"]);
        assert!(crate::vault::load(&root).unwrap().files.iter().eq(s.files().iter()));
        assert_eq!(*s.writer.errors.lock().unwrap(), Vec::<String>::new());
    });
}

/// Another app can bring a text back that Quire saved a moment ago.
#[test]
fn a_note_that_another_app_sets_back_shows_the_old_text() {
    let home = Home::new("setback");
    let root = home.folder("Notes", &[("Plan.md", "one")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Plan.md", None, tx);
        type_text(s, "two ");
        save(s);
        type_text(s, "three ");
        save(s);
        // A late report of the first save is no change.
        s.watcher.as_ref().unwrap().inbox.lock().unwrap().changed.push(("Plan.md".into(), "two one".into()));
        assert!(!s.apply_outside_changes());
        assert_eq!(s.active_text(), "two three one");
        outside(s, &root, "Plan.md", "two one");
        assert!(s.apply_outside_changes());
        assert_eq!(texts(s), ("two one".into(), "two one".into()));
    });
}

#[test]
fn a_folder_that_another_app_makes_or_removes_shows() {
    let home = Home::new("outfolders");
    let root = home.folder("Notes", &[("Old/Plan.md", "one"), ("Draft.md", "two")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, _| {
        let report = |s: &App| {
            let mut b = s.watcher.as_ref().unwrap().inbox.lock().unwrap();
            b.removed.push("Old/Plan.md".into());
            b.gone_folders.push("Old".into());
            b.new_folders.push("Nytt".into());
        };
        // What the watcher saw can be over when the app reads the report.
        report(s);
        assert!(!s.apply_outside_changes());
        assert_eq!((s.folder_list(), s.files().len()), (vec!["Old".to_string()], 2));
        std::fs::remove_dir_all(root.join("Old")).unwrap();
        std::fs::create_dir(root.join("Nytt")).unwrap();
        report(s);
        assert!(s.apply_outside_changes());
        assert_eq!((s.folder_list(), s.files().len()), (vec!["Nytt".to_string()], 1));
    });
}

/// Some editors remove a file and write it again when they save. Its tab and its pin stay.
#[test]
fn a_note_that_is_gone_for_a_moment_keeps_its_tab() {
    let home = Home::new("moment");
    let root = home.folder("Notes", &[("Plan.md", "one"), ("Draft.md", "two")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Plan.md", None, tx);
        s.toggle_pin("Plan.md");
        outside(s, &root, "Plan.md", "new");
        s.watcher.as_ref().unwrap().inbox.lock().unwrap().removed.push("Plan.md".into());
        s.apply_outside_changes();
        assert_eq!((texts(s).0.as_str(), s.tabs.len(), s.pinned.len()), ("new", 1, 1));
        std::fs::remove_file(root.join("Plan.md")).unwrap();
        s.watcher.as_ref().unwrap().inbox.lock().unwrap().removed.push("Plan.md".into());
        assert!(s.apply_outside_changes());
        assert_eq!((s.files().len(), s.tabs.len(), s.pinned.len()), (1, 0, 0));
    });
}

/// A folder that Quire cannot read now, for example on a network drive, still has its notes. A
/// sync must not take them for deleted notes.
#[cfg(unix)]
#[test]
fn notes_in_a_folder_that_cannot_be_read_stay_in_the_list() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new("unreadable");
    let root = home.folder("Notes", &[("Sub/Plan.md", "one"), ("Draft.md", "two")]);
    let mut rt = home.open(&root);
    let mode = |m| std::fs::set_permissions(root.join("Sub"), std::fs::Permissions::from_mode(m)).unwrap();
    with(&mut rt, |s, _| {
        mode(0o000);
        s.watcher.as_ref().unwrap().inbox.lock().unwrap().removed.push("Sub/Plan.md".into());
        s.apply_outside_changes();
        mode(0o755);
        assert_eq!(s.files().len(), 2);
    });
}

/// A full disk can take the copy and not the note, and then each try finds the other text again.
#[test]
fn one_text_of_another_app_gets_one_copy() {
    let home = Home::new("onecopy");
    let root = home.folder("Notes", &[("Plan.md", "one")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Plan.md", None, tx);
        for typed in ["b", "a"] {
            type_text(s, typed);
            put(&root, "Plan.md", b"theirs");
            save(s);
        }
        assert_eq!((disk(&root, "Plan.md"), disk(&root, &copy_of("Plan"))), ("baone".into(), "theirs".into()));
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
    });
}

/// Runs `f` while the writer thread waits for a slow disk, and then lets the thread go on.
#[cfg(unix)]
fn behind(s: &mut App, root: &Path, f: impl FnOnce(&mut App)) {
    let slow = root.join("Slow.md");
    let _ = std::fs::remove_file(&slow);
    assert!(std::process::Command::new("mkfifo").arg(&slow).status().unwrap().success());
    s.writer.save(root, "Slow.md", "", None);
    f(s);
    // The writer reads the old text of the note first.
    std::fs::write(&slow, "").unwrap();
    s.writer.wait(Duration::from_secs(5));
}

#[cfg(unix)]
#[test]
fn a_slow_disk_gets_each_change_in_order() {
    let home = Home::new("slow");
    let root = home.folder("Notes", &[("Plan.md", "one"), ("Draft.md", "two")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        // A new text at the path of a note that goes to the trash.
        behind(s, &root, |s| {
            s.open_file("Plan.md", None, tx);
            type_text(s, "typed ");
            s.delete_note();
            s.writer.save(&root, "Plan.md", "new", Some(None));
        });
        assert_eq!((disk(&root, "Plan.md"), disk(&root, ".trash/Plan.md")), ("new".into(), "typed one".into()));
        // The app waits for a rename, but not forever.
        behind(s, &root, |s| {
            for from in ["Draft.md", "Gone.md"] {
                let (done, _) = std::sync::mpsc::channel();
                s.writer.send(crate::vault::Op::Rename { root: root.clone(), from: from.into(), to: "Idea.md".into(), done });
            }
            s.writer.save(&root, "Idea.md", "three", Some(Some("two".into())));
        });
        assert_eq!((disk(&root, "Idea.md"), root.join("Draft.md").exists()), ("three".into(), false));
        let errors = s.writer.errors.lock().unwrap().join("");
        assert!(errors.starts_with("Could not rename Gone.md: "), "{errors}");
    });
}

/// The last words of a note can wait while the disk still writes the words before them.
#[cfg(unix)]
#[test]
fn a_note_that_is_deleted_during_a_save_leaves_no_copy() {
    use std::io::Write;
    let home = Home::new("during");
    let root = home.folder("Notes", &[]);
    let plan = root.join("Plan.md");
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.vault.as_mut().unwrap().files.insert("Plan.md".into(), "one".into());
        s.open_file("Plan.md", None, tx);
        assert!(std::process::Command::new("mkfifo").arg(&plan).status().unwrap().success());
        type_text(s, "typed ");
        s.flush_notes();
        // This waits until the writer reads the old text of the note.
        let mut old = std::fs::File::options().write(true).open(&plan).unwrap();
        type_text(s, "more ");
        s.delete_note();
        std::fs::remove_file(&plan).unwrap();
        put(&root, "Plan.md", b"one");
        old.write_all(b"one").unwrap();
        drop(old);
        s.writer.wait(Duration::from_secs(5));
        let names: Vec<_> = std::fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, [".trash"]);
        assert_eq!(disk(&root, ".trash/Plan.md"), "typed more one");
    });
}

// ---------- Undo and the caret ----------

fn key(rt: &mut Runtime<App>, c: char) {
    let mods = rune::Mods { shift: false, ctrl: false, alt: false, logo: false, cmd: true };
    rt.key(rune::KeyEvent { key: rune::Key::Command(c), mods });
    rt.frame(1.0 / 60.0);
}

/// Ctrl+Z steps back over a change that did not come from the keyboard, to the text before it
/// and to the typed words before that. The save has the text on screen.
#[test]
fn undo_steps_back_over_a_change_from_elsewhere() {
    let home = Home::new("undo");
    let text = "- [ ] blå 🍦\n\n[[Old]]";
    let root = home.folder("Notes", &[("Plan.md", text), ("Old.md", "x")]);
    let mut rt = home.open(&root);
    type Change = fn(&mut App, &Path, &mut Tx);
    let changes: [(&str, Change); 5] = [
        ("another app", |s, root, _| {
            save(s);
            outside(s, root, "Plan.md", "- [ ] typed blå 🍦 og fløte\n\n[[Old]]");
            assert!(s.apply_outside_changes());
        }),
        ("a task in the preview", |s, _, _| s.toggle_task(0)),
        ("a rename of a linked note", |s, _, tx| {
            s.open_file("Old.md", None, tx);
            rename_to(s, "Ny", tx);
            rename_to(s, "Old", tx);
            rename_to(s, "Nå", tx);
            s.open_file("Plan.md", None, tx);
        }),
        ("the toolbar", |s, _, tx| s.format(crate::format::Fmt::Bold, tx)),
        ("sync", |s, _, _| {
            save(s);
            let seen = crate::sync::sign::sha256_hex(s.files()["Plan.md"].as_bytes());
            let pull = crate::sync::Pull { path: "Plan.md".into(), text: "sync".into(), seen: Some(seen), device: "phone".into() };
            s.apply_sync(crate::sync::Outcome { pulls: vec![pull], ..Default::default() });
        }),
    ];
    for (what, change) in changes {
        with(&mut rt, |s, tx| {
            s.open_file("Plan.md", None, tx);
            s.set_text("Plan.md", text.into());
            s.edits.clear();
            s.ensure_edit();
            s.cur_edit().set_caret("- [ ] ".len());
            s.focus_editor(tx);
            type_text(s, "typed ");
        });
        let typed = "- [ ] typed blå 🍦\n\n[[Old]]";
        with(&mut rt, |s, tx| change(s, &root, tx));
        with(&mut rt, |s, tx| {
            let (note, editor) = texts(s);
            assert!(note != typed && note == editor, "{what}: {note:?} {editor:?}");
            s.focus_editor(tx);
        });
        let steps = if what == "a rename of a linked note" { 3 } else { 1 };
        for _ in 0..steps {
            key(&mut rt, 'z');
        }
        with(&mut rt, |s, _| assert_eq!(texts(s), (typed.into(), typed.into()), "one step back over {what}"));
        key(&mut rt, 'z');
        with(&mut rt, |s, _| {
            assert_eq!(s.active_text(), text, "the typed words undo after {what}");
            save(s);
            assert_eq!(disk(&root, "Plan.md"), text);
        });
    }
}

#[test]
fn the_caret_stays_at_its_words_when_the_text_changes() {
    let old = "Blå 🍦\nfløte og bær\nslutt";
    for (new, before) in [
        ("Ny linje\nBlå 🍦\nfløte og bær\nslutt", "og bær"),
        ("Blå 🍦\nfløte og bær\nslutt og mer", "og bær"),
        ("fløte og bær\nslutt", "og bær"),
        ("Blå 🍦🍦\nfløte og bær\nslutt", "og bær"),
    ] {
        let mut e = rune::TextEdit::new(old);
        let at = old.find(before).unwrap();
        e.set_selection(at, at + before.len());
        crate::app::put_text(&mut e, new);
        assert_eq!((e.text.as_str(), e.selected()), (new, before));
    }
    // A caret in the text that is gone never lands inside a letter, and the status bar and the
    // toolbar can read the text around it.
    let home = Home::new("caret");
    let root = home.folder("Notes", &[("Plan.md", old)]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| s.open_file("Plan.md", None, tx));
    for new in ["å", "🍦", "", "Blæ🍦\nø", "æøå🍦æøå🍦"] {
        for at in 0..=old.len() {
            with(&mut rt, |s, _| {
                s.set_text("Plan.md", old.into());
                s.cur_edit().set_selection(at, old.len());
                s.set_text("Plan.md", new.into());
                let e = s.cur_edit();
                assert!(e.text.is_char_boundary(e.anchor) && e.text.is_char_boundary(e.focus));
            });
        }
    }
}

// ---------- Passwords ----------

/// The locked note from `SYNC.md`. The password `tiger lily` opens it.
const LOCKED: &str = "%QUIRE-LOCKED-NOTE v1 pbkdf2-sha256 1000 MDEyMzQ1Njc4OWFiY2RlZg==

This note is locked with a password. Open it in Quire to read it.

UVVJUkUxuYsECSutmGY8MVrT44GXP+mqVNaRrkyLtnVcXqlJUQ/+AdtwaCyZUuSDFLdqVw==
";

#[test]
fn a_typed_password_stays_with_its_note() {
    let home = Home::new("passwords");
    let root = home.folder("Notes", &[("A.md", LOCKED), ("B.md", LOCKED), ("C.md", "plain")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("C.md", None, tx);
        s.open_file("A.md", None, tx);
        s.field("unlock-pass", String::new).replace_text("wrong password");
        s.unlock(tx);
        assert!(s.unlock_error.is_some());
        s.open_file("B.md", None, tx);
        assert!(s.unlock_error.is_none() && !s.fields.contains_key("unlock-pass"), "another tab");
        s.field("unlock-pass", String::new).replace_text("secret");
        s.close_tab("B.md");
        assert!(!s.fields.contains_key("unlock-pass"), "a closed tab");
        // A press on a task box can come after another device locked the note.
        s.active = Some("A.md".into());
        s.toggle_task(0);
        assert_eq!(s.files()["A.md"], LOCKED);
        // The dialog locks the note that it opened for, and no other one.
        s.open_file("C.md", None, tx);
        s.ask_lock(tx);
        assert!(s.lock_dialog.is_some());
        std::fs::remove_file(root.join("C.md")).unwrap();
        s.watcher.as_ref().unwrap().inbox.lock().unwrap().removed.push("C.md".into());
        s.apply_outside_changes();
        assert!(s.lock_dialog.is_none(), "the note is gone");
    });
}

/// The editor of a locked note is empty, and that is no text to go back to.
#[test]
fn undo_stops_at_a_change_of_the_password_on_another_device() {
    let home = Home::new("elsewhere");
    let root = home.folder("Notes", &[("Diary.md", LOCKED)]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Diary.md", None, tx);
        for by_sync in [false, true] {
            for (text, shown) in [("dear diary", "dear diary"), (LOCKED, "")] {
                if by_sync {
                    let seen = Some(crate::sync::sign::sha256_hex(s.files()["Diary.md"].as_bytes()));
                    let pull = crate::sync::Pull { path: "Diary.md".into(), text: text.into(), seen, device: "phone".into() };
                    s.apply_sync(crate::sync::Outcome { pulls: vec![pull], ..Default::default() });
                } else {
                    outside(s, &root, "Diary.md", text);
                    s.apply_outside_changes();
                }
                assert_eq!((s.files()["Diary.md"].as_str(), s.edits["Diary.md"].text.as_str()), (text, shown));
                s.cur_edit().undo();
                s.after_edit();
                let typed = s.cur_edit().text.clone();
                assert_eq!((s.files()["Diary.md"].as_str(), typed.as_str()), (text, shown));
            }
        }
    });
}

// ---------- The state file ----------

fn state(home: &Home) -> PathBuf {
    home.dir.join("cfg/quire/state.json")
}

#[test]
fn settings_that_quire_cannot_read_are_kept() {
    let home = Home::new("badstate");
    for bad in [r#"{"seeded":true,"settings":{"sync":{"pass":"tiger lily""#, r#"{"settings":{"size":"big","sync":{"pass":"tiger lily"}}}"#] {
        std::fs::write(state(&home), bad).unwrap();
        let mut app = crate::app::init();
        let copy = state(&home).with_extension("json.bad");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), bad);
        assert_eq!(app.notice.take().unwrap(), "Quire could not read its settings, so it starts with new ones. The old file is ~/cfg/quire/state.json.bad.");
        app.persist.settings.size = 18;
        app.flush_all();
        assert_eq!(crate::store::load().settings.size, 18);
        assert!(crate::app::init().notice.is_none(), "the next start is a normal one");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(state(&home)).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }
}

/// Two copies of Quire run at the same time. Each one saves the state when it quits.
#[test]
fn two_copies_of_quire_keep_each_others_settings() {
    let home = Home::new("twocopies");
    let (a, b) = (home.folder("A", &[("Plan.md", "one")]), home.folder("B", &[("Draft.md", "two")]));
    let mut one = home.open(&a);
    with(&mut one, |s, _| s.flush_all());
    let mut two = home.open(&b);
    with(&mut two, |s, tx| {
        s.persist.settings.sync.pass = "tiger lily".into();
        s.persist.settings.sync.cfg.entry("s3".into()).or_default().insert("secret".into(), "key".into());
        s.open_file("Draft.md", None, tx);
        s.toggle_pin("Draft.md");
        s.flush_all();
    });
    with(&mut one, |s, tx| {
        s.persist.settings.theme = "dark".into();
        s.open_file("Plan.md", None, tx);
        s.flush_all();
        s.persist.settings.size = 20;
        s.flush_all();
    });
    let p = crate::store::load();
    assert_eq!((p.settings.theme.as_str(), p.settings.size, p.settings.sync.pass.as_str()), ("dark", 20, "tiger lily"));
    assert_eq!(p.settings.sync.cfg["s3"]["secret"], "key");
    let paths: Vec<&Path> = p.vaults.iter().map(|v| v.path.as_path()).collect();
    assert!(paths.contains(&a.as_path()) && paths.contains(&b.as_path()), "{paths:?}");
    let ses = |r: &Path| p.sessions[r.to_str().unwrap()].clone();
    assert_eq!((ses(&a).tabs, ses(&b).pinned), (vec!["Plan.md".to_string()], vec!["Draft.md".to_string()]));
    // What one copy removes stays removed.
    with(&mut two, |s, _| {
        s.toggle_pin("Draft.md");
        s.forget_vault(&a);
        s.persist.settings.sync.cfg.clear();
        s.flush_all();
    });
    let p = crate::store::load();
    assert!(p.vaults.iter().all(|v| v.path != a) && p.settings.sync.cfg.is_empty());
    assert!(p.sessions[b.to_str().unwrap()].pinned.is_empty());
    assert_eq!(p.settings.theme, "dark");
}

#[cfg(unix)]
#[test]
fn a_save_that_fails_leaves_the_state_file_as_it_is() {
    use std::os::unix::ffi::OsStringExt;
    let home = Home::new("statefail");
    let root = home.folder("Notes", &[("Plan.md", "one")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, _| {
        s.persist.settings.sync.pass = "tiger lily".into();
        s.flush_all();
        // JSON has no way to write this path.
        s.persist.vaults.push(crate::store::VaultRef { name: "x".into(), path: std::ffi::OsString::from_vec(b"/tmp/bl\xe5".to_vec()).into() });
        assert!(crate::store::save(&s.persist).is_err());
    });
    assert_eq!(crate::store::load().settings.sync.pass, "tiger lily");
}

#[test]
fn quire_starts_where_it_quit() {
    let home = Home::new("start");
    let root = home.folder("Notes", &[("Plan.md", "one")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, _| s.flush_all());
    assert!(crate::app::init().screen == crate::app::Screen::Vault);
    with(&mut rt, |s, tx| {
        s.go_welcome(tx);
        s.forget_vault(&root);
        s.flush_all();
    });
    let app = crate::app::init();
    assert!(app.screen == crate::app::Screen::Welcome && app.persist.vaults.is_empty(), "a forgotten folder stays forgotten");
    // A folder that is not there now: the welcome screen says why.
    with(&mut rt, |s, tx| {
        s.open_vault(root.clone(), tx);
        s.flush_all();
    });
    std::fs::remove_dir_all(&root).unwrap();
    let app = crate::app::init();
    assert!(app.screen == crate::app::Screen::Welcome);
    assert_eq!(app.notice.unwrap(), "Could not open ~/Notes: No such file or directory (os error 2)");
}

// ---------- Images and names on disk ----------

#[test]
fn a_moved_note_keeps_its_images() {
    let home = Home::new("moveimages");
    let text = "![a](../attachments/x%201.png \"T\") ![b](<own bær.png>)\n![c](attachments/x%201.png) ![d](../gone.png) ![[x 1.png]] ![e](https://x.no/a.png)\n\n```\n![f](own.png)\n```\n";
    let root = home.folder("Notes", &[("Drafts/Plan.md", text), ("attachments/x 1.png", ""), ("Drafts/own bær.png", ""), ("Drafts/own.png", "")]);
    let mut rt = home.open(&root);
    with(&mut rt, |s, tx| {
        s.open_file("Drafts/Plan.md", None, tx);
        let source = |s: &App| -> Vec<bool> {
            let imgs = s.active_text().split("![").skip(1).filter_map(|i| crate::md::image_at(&format!("![{i}")).map(|x| x.0));
            imgs.map(|i| matches!(s.image_source(&i), crate::images::Source::File(p) if p.is_file())).collect()
        };
        let before = source(s);
        s.move_note("Drafts/Plan.md", "", tx);
        assert_eq!(source(s)[..5], before[..5]);
        assert_eq!(
            s.active_text(),
            text.replace("../attachments/x%201.png", "attachments/x%201.png").replace("<own bær.png>", "Drafts/own%20bær.png")
        );
        // From the root it moves on with no change: the paths from the folder root still work.
        let at_root = s.active_text().to_string();
        s.move_note("Plan.md", "Mål/2026", tx);
        assert_eq!(s.active_text(), at_root);
        save(s);
        assert_eq!(disk(&root, "Mål/2026/Plan.md"), at_root);
    });
}

/// A file name that is not UTF-8 has no note path. A save would make a second file beside it.
#[cfg(target_os = "linux")]
#[test]
fn a_file_name_that_is_not_utf8_is_no_note() {
    use std::os::unix::ffi::OsStringExt;
    let home = Home::new("rawname");
    let root = home.folder("Notes", &[("Plan.md", "one")]);
    std::fs::write(root.join(std::ffi::OsString::from_vec(b"Bl\xe5b\xe6r.md".to_vec())), "two").unwrap();
    assert_eq!(crate::vault::load(&root).unwrap().files.keys().collect::<Vec<_>>(), ["Plan.md"]);
    assert_eq!(crate::vault::count_notes(&root), 1);
}
